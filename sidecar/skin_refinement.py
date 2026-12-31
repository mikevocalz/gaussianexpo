"""Identity-preserving, multi-scale skin colour refinement for GNM Head v4 Gaussian clouds.

Stage A only: it runs once, offline, after identity fitting and Gaussian sampling and before
the Avatar Bundle is written. Only SH DC colour of eligible skin splats changes. Positions,
scales, rotations, opacity, higher-order SH, splat count and order are never touched.
Eligibility comes from the GNM Head v4 anatomical vertex groups carried by the fitted mesh,
then hair, beard and distinctive markings are protected against the person's own skin colour.
"""
import argparse
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
import struct
from tempfile import TemporaryDirectory

import numpy as np
from scipy.spatial import cKDTree

if __package__:
    from . import head_glb
    from .gnm_head import verify_archives
    from .surface import components
else:
    import head_glb
    from gnm_head import verify_archives
    from surface import components

VERSION = 1
DEFAULTS = dict(enabled=True, strength=1.0, preserveDetail=True, preserveComplexion=True,
                fineSigmaMm=1.35, fineNeighbors=24, broadSigmaMm=6.8, broadNeighbors=260,
                midFrequencyReduction=0.67, fineFrequencyReduction=0.16, chromaCorrection=0.38,
                luminanceCorrection=0.26, highlightCompression=22, noseStrength=0.64,
                aiReferenceRefinement=False)
LUMA = np.array([0.25, 0.63, 0.12])
SH_C0 = 0.28209479

REFERENCES = {
    "forehead": ("forehead_region",),
    "left_cheek": ("left_cheek_region",),
    "right_cheek": ("right_cheek_region",),
    "temples": ("left_temple_region", "right_temple_region"),
    "nose": ("nose_region",),
}
ELIGIBLE = ("forehead_region", "left_temple_region", "right_temple_region", "left_cheek_region",
            "right_cheek_region", "left_zygomatic_region", "right_zygomatic_region",
            "left_infraorbital_region", "right_infraorbital_region", "left_parotid_region",
            "right_parotid_region", "nose_region", "chin_region", "upper_lip_region",
            "lower_lip_region")
PROTECTED = ("left_brow_region", "middle_brow_region", "right_brow_region", "left_orbital_region",
             "right_orbital_region", "eye_sockets", "eyes", "upper_lip", "lower_lip", "mouth_sock",
             "teeth", "gums", "tongue", "ears")

# Feathering and protection thresholds. Distances are millimetres on the fitted surface;
# colour ratios are relative to the person's own reference skin, never to a fixed tone.
FEATHER_MM = (1.5, 9.0)
OUTLINE_FEATHER_MM = (2.0, 20.0)
NOSE_FEATHER_MM = 4.0
SURFACE_HEIGHT_MM = (0.6, 1.2)
TARGET_SIGMA_MM = 15.0
CORRESPONDENCE_MM = 25.0
HAIR_RATIO = (0.55, 0.85)
MARKING_CONTRAST = (10.0, 22.0)
RELIABLE_REGION = 0.5
MIN_DETAIL_RETENTION = 0.70
CHUNK = 4096


class ProviderUnavailable(RuntimeError):
    """The optional AI reference provider cannot run here."""


class RejectedRefinement(RuntimeError):
    """The refined colours failed the stage's own quality gate."""


def settings(overrides=None):
    """Validated skin refinement settings. Unknown keys and out-of-range values are errors."""
    cfg = dict(DEFAULTS)
    overrides = {} if overrides is None else dict(overrides)
    unknown = set(overrides) - set(DEFAULTS)
    if unknown:
        raise ValueError(f"unknown skinRefinement settings: {sorted(unknown)}")
    cfg.update(overrides)
    for key in ("enabled", "preserveDetail", "preserveComplexion", "aiReferenceRefinement"):
        if type(cfg[key]) is not bool:
            raise ValueError(f"skinRefinement.{key} must be a boolean")
    for key in ("fineNeighbors", "broadNeighbors"):
        if type(cfg[key]) is not int or not 2 <= cfg[key] <= 1024:
            raise ValueError(f"skinRefinement.{key} must be an integer in 2..1024")
    numeric = dict(strength=(0, 1), midFrequencyReduction=(0, 1), fineFrequencyReduction=(0, 1),
                   chromaCorrection=(0, 1), luminanceCorrection=(0, 1), noseStrength=(0, 1),
                   highlightCompression=(0, 255), fineSigmaMm=(0.05, 50), broadSigmaMm=(0.05, 50))
    for key, (low, high) in numeric.items():
        value = cfg[key]
        if type(value) not in (int, float) or not np.isfinite(value) or not low <= value <= high:
            raise ValueError(f"skinRefinement.{key} must be within {low}..{high}")
        cfg[key] = float(value)
    if cfg["fineSigmaMm"] >= cfg["broadSigmaMm"]:
        raise ValueError("skinRefinement.fineSigmaMm must be smaller than broadSigmaMm")
    if cfg["aiReferenceRefinement"]:
        raise ProviderUnavailable(
            "skinRefinement.aiReferenceRefinement: provider unavailable. Qwen-Image-3.5 has no "
            "official checkpoint and inference interface that this sidecar can validate, and no "
            "other provider is configured. Photos are never uploaded. Set it to false.")
    return cfg


def fingerprint(cfg):
    return hashlib.sha256(json.dumps(cfg, sort_keys=True).encode()).hexdigest()


def sh_to_rgb(dc):
    return (0.5 + SH_C0 * np.asarray(dc, np.float64)) * 255


def rgb_to_sh(rgb):
    return (np.asarray(rgb, np.float64) / 255 - 0.5) / SH_C0


def luminance(rgb):
    return rgb @ LUMA


def chroma(rgb):
    return rgb - luminance(rgb)[..., None]


def smoothstep(low, high, x):
    t = np.clip((np.asarray(x, np.float64) - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def _weighted_median(values, weights):
    order = np.argsort(values, kind="stable")
    cumulative = np.cumsum(weights[order])
    return values[order[np.searchsorted(cumulative, cumulative[-1] / 2)]]


def _robust_rgb(rgb, weights):
    keep = weights > 0
    if keep.sum() < 8:
        return None
    return np.array([_weighted_median(rgb[keep, c], weights[keep]) for c in range(3)])


@dataclass(frozen=True)
class SplatLabels:
    """Per-splat anatomy. Distances in millimetres; weights in [0, 1]."""
    positions_mm: np.ndarray
    normals: np.ndarray
    component: np.ndarray
    geometric: np.ndarray
    nose: np.ndarray
    region_mm: np.ndarray


def _groups(model):
    names = [str(n) for n in model["vertex_group_names"]]
    groups = dict(zip(names, np.asarray(model["vertex_groups"]) > 0.5))
    missing = set(ELIGIBLE + PROTECTED + ("skin_exterior", "hockey_mask")) - set(groups)
    if missing:
        raise ValueError(f"GNM Head v4 vertex groups missing: {sorted(missing)}")
    return groups


def studio_vertex_ids(model, triangles):
    """Recover the GNM Head v4 vertex index of every Studio rig vertex and check registration."""
    skin = head_glb.skin_faces(model)
    first, first_index, _ = head_glb.primitive_vertices(model, skin, True)
    second, second_index, _ = head_glb.primitive_vertices(model, ~skin, False)
    ids = np.concatenate((first, second))
    expected = np.concatenate((first_index, second_index + len(first))).reshape(-1, 3)
    tri = np.asarray(triangles).reshape(-1, 3)
    if tri.shape != expected.shape or not np.array_equal(tri, expected):
        raise ValueError("rig triangles are not the Studio GNM Head v4 layout")
    return ids


def vertex_normals(vertices, triangles):
    return head_glb.normals(np.asarray(vertices, np.float64), np.asarray(triangles).reshape(-1, 3))


def label_splats(positions, vertices, triangles, vertex_ids, model, candidates=None):
    """Assign anatomy to splats from the fitted mesh they were sampled on.

    positions and vertices are metres in the same frame. vertex_ids maps each mesh vertex to
    its GNM Head v4 index. candidates optionally restricts refinement to known skin samples.
    """
    positions = np.asarray(positions, np.float64)
    vertices = np.asarray(vertices, np.float64)
    groups = _groups(model)
    model_tri = np.asarray(model["triangles"])
    count = len(model["template_vertex_positions"])
    any_of = lambda names: np.logical_or.reduce([groups[n] for n in names])
    eligible_model = any_of(ELIGIBLE) & groups["skin_exterior"] & ~any_of(PROTECTED)
    eligible = eligible_model[vertex_ids]
    component = components(model_tri, count)[vertex_ids]
    normals = vertex_normals(vertices, triangles)
    tree = cKDTree(vertices * 1000)
    mm = positions * 1000
    distance, nearest = tree.query(mm, k=3)
    weight = 1 / np.maximum(distance, 1e-3)
    weight /= weight.sum(1, keepdims=True)
    normal = np.einsum("nk,nkc->nc", weight, normals[nearest])
    normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-12)
    closest = nearest[:, 0]
    height = np.abs(np.einsum("nc,nc->n", mm - vertices[closest] * 1000, normals[closest]))
    if eligible.all() or not eligible.any():
        raise ValueError("mesh has no protected or no eligible skin vertices")
    to_protected = cKDTree(vertices[~eligible] * 1000).query(mm)[0]
    outline = (groups["skin_exterior"] & ~groups["hockey_mask"])[vertex_ids]
    if not outline.any():
        raise ValueError("mesh has no skin outside the face")
    to_outline = cKDTree(vertices[outline] * 1000).query(mm)[0]
    geometric = smoothstep(*FEATHER_MM, to_protected) * eligible[closest]
    geometric *= smoothstep(*OUTLINE_FEATHER_MM, to_outline)
    geometric *= 1 - smoothstep(*SURFACE_HEIGHT_MM, height)
    if candidates is not None:
        geometric *= np.asarray(candidates, bool)
    region_mm = np.empty((len(mm), len(REFERENCES)))
    for column, names in enumerate(REFERENCES.values()):
        members = any_of(names)[vertex_ids]
        if not members.any():
            raise ValueError(f"reference region {names} absent from mesh")
        distance_to_region = cKDTree(vertices[members] * 1000).query(mm)[0]
        region_mm[:, column] = np.where(members[closest], 0.0, distance_to_region)
    nose = 1 - smoothstep(0, NOSE_FEATHER_MM, region_mm[:, list(REFERENCES).index("nose")])
    return SplatLabels(mm, normal, component[closest], geometric, nose, region_mm)


def target_field(region_mm, references):
    """Blend per-region reference colours by anatomical proximity, without seams.

    Regions missing from references (mostly covered by hair or beard) do not vote.
    """
    columns = [i for i, name in enumerate(REFERENCES) if name in references]
    if not columns:
        raise ValueError("no reliable skin reference region")
    table = np.array([references[name] for name in REFERENCES if name in references], np.float64)
    distance = region_mm[:, columns]
    excess = distance - distance.min(1, keepdims=True)
    weight = np.exp(-0.5 * (excess / TARGET_SIGMA_MM) ** 2)
    return weight @ table / weight.sum(1, keepdims=True)


def correspondence(region_mm, references):
    """Confidence that a splat corresponds anatomically to a reliable reference region."""
    columns = [i for i, name in enumerate(REFERENCES) if name in references]
    nearest = region_mm[:, columns].min(1)
    return np.exp(-0.5 * (nearest / CORRESPONDENCE_MM) ** 2)


def hair_likeness(rgb, anchor):
    """Hair, beard and brow evidence: much darker than the person's own anchor skin."""
    ratio = luminance(rgb) / np.maximum(luminance(np.asarray(anchor, np.float64)), 1)
    return 1 - smoothstep(*HAIR_RATIO, ratio)


def _anchor_regions(region_mm):
    """Forehead, temples and nose: anatomically beard-free reference skin."""
    names = list(REFERENCES)
    return np.minimum.reduce([region_mm[:, names.index(n)] for n in ("forehead", "temples", "nose")])


def _neighbourhood(labels, colours, confidence, rows, sigma, k):
    """Normalised distance-weighted colours over splats with confidence > 0."""
    pool = np.flatnonzero(confidence > 0)
    k = min(k, len(pool))
    tree = cKDTree(labels.positions_mm[pool])
    out = np.empty((len(rows), 3))
    for start in range(0, len(rows), CHUNK):
        sl = rows[start:start + CHUNK]
        distance, index = tree.query(labels.positions_mm[sl], k=k)
        if k == 1:
            distance, index = distance[:, None], index[:, None]
        nb = pool[index]
        w = np.exp(-0.5 * (distance / sigma) ** 2) * np.maximum(0.04, confidence[nb])
        facing = np.einsum("nc,nkc->nk", labels.normals[sl], labels.normals[nb])
        w *= smoothstep(0.0, 0.5, facing)
        w *= labels.component[nb] == labels.component[sl][:, None]
        total = w.sum(1)
        mean = np.einsum("nk,nkc->nc", w, colours[nb]) / np.maximum(total, 1e-12)[:, None]
        out[start:start + len(sl)] = np.where(total[:, None] > 0, mean, colours[sl])
    return out


def reconstruction_references(rgb, labels, weight, local):
    """Per-region robust median of the reconstruction's own skin colours.

    Splats much darker than the anchor skin are hair or beard and never set a reference.
    A region that is mostly hair-covered is left out rather than averaged.
    """
    anchor_rows = (_anchor_regions(labels.region_mm) < 0.5) & (weight > 0.5)
    anchor = _robust_rgb(rgb, anchor_rows * weight)
    if anchor is None:
        raise ValueError("not enough forehead, temple or nose skin for a reference colour")
    skin = weight * (1 - hair_likeness(local, anchor))
    result = {}
    for column, name in enumerate(REFERENCES):
        inside = (labels.region_mm[:, column] < 0.5) & (weight > 0.5)
        if skin[inside].sum() < RELIABLE_REGION * weight[inside].sum():
            continue
        value = _robust_rgb(rgb, inside * skin)
        if value is not None:
            result[name] = value
    return result


@dataclass(frozen=True)
class Result:
    rgb: np.ndarray
    changed: np.ndarray
    report: dict


def refine(rgb, labels, references=None, overrides=None):
    """Refine SH DC colour (RGB 0-255) of eligible skin splats. Returns a Result.

    references maps forehead, left_cheek, right_cheek, temples and nose to RGB. Without
    them, robust medians of the reconstruction's own skin are used.
    """
    cfg = settings(overrides)
    rgb = np.asarray(rgb, np.float64)
    if rgb.shape != (len(labels.geometric), 3) or not np.isfinite(rgb).all():
        raise ValueError("expected finite N x 3 RGB matching the labels")
    unchanged = Result(rgb.copy(), np.zeros(len(rgb), bool), dict(applied=False))
    if not cfg["enabled"] or cfg["strength"] == 0:
        return unchanged
    geometric = labels.geometric
    candidates = np.flatnonzero(geometric > 0)
    if len(candidates) < 32:
        raise ValueError("too few eligible skin splats")
    fine_sigma, broad_sigma = cfg["fineSigmaMm"], cfg["broadSigmaMm"]
    fine_k, broad_k = cfg["fineNeighbors"], cfg["broadNeighbors"]
    local = rgb.copy()
    local[candidates] = _neighbourhood(labels, rgb, geometric, candidates, fine_sigma, fine_k)
    source = "photographs" if references is not None else "reconstruction"
    if references is None:
        references = reconstruction_references(rgb, labels, geometric, local)
    target = target_field(labels.region_mm, references)
    hair = np.zeros(len(rgb))
    hair[candidates] = np.maximum(hair_likeness(local[candidates], target[candidates]),
                                  hair_likeness(rgb[candidates], target[candidates]))
    mask = geometric * (1 - hair)
    if cfg["preserveDetail"]:
        surround = _neighbourhood(labels, rgb, mask, candidates, broad_sigma, broad_k)
        marking = np.zeros(len(rgb))
        marking[candidates] = smoothstep(*MARKING_CONTRAST, luminance(surround) - luminance(local[candidates]))
        mask = mask * (1 - marking)
    rows = np.flatnonzero(mask > 0)
    if len(rows) < 32:
        raise ValueError("too few eligible skin splats after protection")
    fine = _neighbourhood(labels, rgb, mask, rows, fine_sigma, fine_k)
    broad = _neighbourhood(labels, rgb, mask, rows, broad_sigma, broad_k)
    original = rgb[rows]
    t = target[rows]
    broad_l = luminance(broad)
    correction = (np.clip(luminance(t) - broad_l, -48, 16) * cfg["luminanceCorrection"]
                  - smoothstep(152, 210, broad_l) * cfg["highlightCompression"])[:, None]
    correction = correction + cfg["chromaCorrection"] * np.clip(chroma(t) - chroma(broad), -31, 31)
    correction *= correspondence(labels.region_mm[rows], references)[:, None]
    strength = cfg["strength"] * (1 - (1 - cfg["noseStrength"]) * labels.nose[rows])
    amount = mask[rows] * strength
    change = (cfg["midFrequencyReduction"] * (broad - fine)
              + cfg["fineFrequencyReduction"] * (fine - original) + correction) * amount[:, None]
    if cfg["preserveComplexion"]:
        change -= change.sum(0) / amount.sum() * amount[:, None]
    refined = rgb.copy()
    refined[rows] = np.clip(original + change, 0, 255)
    changed = np.zeros(len(rgb), bool)
    changed[rows] = np.any(refined[rows] != original, axis=1)
    report = quality(rgb, refined, labels, mask, rows, cfg)
    report.update(applied=True, references=source, settings=fingerprint(cfg),
                  strength=cfg["strength"], splats=int(changed.sum()),
                  referenceColours={k: [round(float(c), 2) for c in v] for k, v in references.items()})
    return Result(refined, changed, report)


def quality(before, after, labels, mask, rows, cfg):
    """Reject waxy results: fine detail must survive and the complexion must not drift."""
    core = rows[mask[rows] > 0.5]
    if len(core) < 32:
        raise RejectedRefinement("too few confidently eligible skin splats to evaluate")
    weight = np.where(mask > 0.5, 1.0, 0.0)
    old = _neighbourhood(labels, before, weight, core, cfg["fineSigmaMm"], cfg["fineNeighbors"])
    new = _neighbourhood(labels, after, weight, core, cfg["fineSigmaMm"], cfg["fineNeighbors"])
    detail_before = np.std(luminance(before[core]) - luminance(old))
    detail_after = np.std(luminance(after[core]) - luminance(new))
    retention = float(detail_after / detail_before) if detail_before > 1e-9 else 1.0
    shift = float(luminance(after[rows]).mean() - luminance(before[rows]).mean())
    report = dict(detailRetention=round(retention, 4), meanLuminanceShift=round(shift, 4))
    if retention < MIN_DETAIL_RETENTION:
        raise RejectedRefinement(f"waxy skin: only {retention:.2f} of fine luminance detail kept")
    if cfg["preserveComplexion"] and abs(shift) > 2.0:
        raise RejectedRefinement(f"complexion drifted by {shift:.2f} luminance levels")
    return report


def provenance(base, report):
    if not report.get("applied"):
        return base
    text = (f"{base} Skin refinement v{VERSION}: strength {report['strength']:.2f}, "
            f"{report['references']} references, {report['splats']} skin splats, "
            f"settings {report['settings'][:12]}.")
    if len(text) > 512:
        raise ValueError("manifest provenance would exceed 512 characters")
    return text


def photo_references(model, fit, photos, cell=4, depth_mm=4.0):
    """Robust per-region skin colour from registered front, left and right photographs.

    fit holds per-view camera-space vertices xyz [1, V, 1, N, 3] in metres and projected
    pixels xy [1, V, 1, N, 2] from the identity fit. photos are the matching RGB arrays.
    Each view's median is weighted by visibility, viewing angle and sample confidence.
    """
    groups = _groups(model)
    tri = np.asarray(model["triangles"])
    xyz_all, xy_all = np.asarray(fit["xyz"]), np.asarray(fit["xy"])
    if xyz_all.shape[1] != len(photos) or xy_all.shape[1] != len(photos):
        raise ValueError("expected one registered fit per photograph")
    medians = {name: [] for name in REFERENCES}
    for view, photo in enumerate(photos):
        photo = np.asarray(photo)
        if photo.dtype != np.uint8 or photo.ndim != 3 or photo.shape[2] != 3:
            raise ValueError("expected RGB uint8 photographs")
        xyz, xy = xyz_all[0, view, 0].astype(np.float64), xy_all[0, view, 0].astype(np.float64)
        if xyz[:, 2].min() <= 0 or not np.isfinite(xy).all():
            raise ValueError("expected positive camera depth and finite projections")
        normal = head_glb.normals(xyz, tri)
        ray = xyz / np.linalg.norm(xyz, axis=1, keepdims=True)
        facing = np.maximum(0, -(ray * normal).sum(1))
        h, w = photo.shape[:2]
        inside = (xy[:, 0] >= 0) & (xy[:, 0] <= w - 1) & (xy[:, 1] >= 0) & (xy[:, 1] <= h - 1)
        bins = (np.floor(xy[:, 1].clip(0, h - 1) / cell) * (w // cell + 1)
                + np.floor(xy[:, 0].clip(0, w - 1) / cell)).astype(np.int64)
        nearest = np.full(bins.max() + 1, np.inf)
        front = inside & (facing > 0)
        np.minimum.at(nearest, bins[front], xyz[front, 2])
        visible = front & (xyz[:, 2] <= nearest[bins] + depth_mm / 1000)
        x, y = xy[:, 0].clip(0, w - 1), xy[:, 1].clip(0, h - 1)
        x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
        x1, y1 = np.minimum(x0 + 1, w - 1), np.minimum(y0 + 1, h - 1)
        dx, dy = (x - x0)[:, None], (y - y0)[:, None]
        sample = ((photo[y0, x0] * (1 - dx) + photo[y0, x1] * dx) * (1 - dy)
                  + (photo[y1, x0] * (1 - dx) + photo[y1, x1] * dx) * dy)
        confidence = ((sample.max(1) < 250) & (sample.min(1) > 6)).astype(np.float64)
        weight = visible * facing ** 2 * confidence * smoothstep(0.25, 0.6, facing)
        for name, names in REFERENCES.items():
            region = np.logical_or.reduce([groups[n] for n in names]) & groups["skin_exterior"]
            value = _robust_rgb(sample[region], weight[region])
            if value is not None:
                medians[name].append((value, float(weight[region].sum())))
    result = {}
    for name, entries in medians.items():
        if not entries:
            raise ValueError(f"no photograph sees the {name} region")
        values = np.array([v for v, _ in entries])
        weights = np.array([w for _, w in entries])
        result[name] = weights @ values / weights.sum()
    return result


def read_rig(data):
    """Vertices and triangles of a GNMP v1 pack."""
    if data[:8] != b"GNMP\x01\0\0\0":
        raise ValueError("expected a GNMP v1 rig")
    offset = 8

    def count():
        nonlocal offset
        value = struct.unpack_from("<I", data, offset)[0]
        offset += 4
        return value

    n = count()
    vertices = np.frombuffer(data, "<f4", 3 * n, offset).reshape(n, 3)
    offset += 12 * n
    skip = count()
    offset += skip
    skip = 4 * count()
    offset += skip
    t = count()
    triangles = np.frombuffer(data, "<u4", 3 * t, offset).reshape(t, 3)
    if not t or triangles.max() >= n:
        raise ValueError("invalid rig triangles")
    return vertices, triangles


def read_ply(data):
    """Header, float32 rows and property names of a binary little-endian PLY."""
    head, sep, body = data.partition(b"end_header\n")
    lines = head.decode("ascii").split("\n")
    if not sep or lines[0] != "ply" or lines[1] != "format binary_little_endian 1.0":
        raise ValueError("expected a binary little-endian PLY")
    count = [int(l.split()[2]) for l in lines if l.startswith("element vertex ")]
    props = [l.split()[2] for l in lines if l.startswith("property ")]
    if len(count) != 1 or any(not l.startswith("property float ") for l in lines if l.startswith("property ")):
        raise ValueError("expected one float32 vertex element")
    if not {"x", "y", "z", "f_dc_0", "f_dc_1", "f_dc_2"} <= set(props):
        raise ValueError("PLY lacks positions or SH DC colour")
    if len(body) != count[0] * 4 * len(props):
        raise ValueError("PLY length does not match its header")
    rows = np.frombuffer(body, "<f4").reshape(count[0], len(props))
    return head + sep, rows, props


def refine_bundle(source, dest, model, overrides=None, references=None):
    """Write a refined copy of a Studio GNM Head v4 Avatar Bundle. The source is untouched."""
    source, dest = Path(source), Path(dest)
    if dest.exists():
        raise FileExistsError(dest)
    manifest = json.loads((source / "manifest.json").read_text())
    if manifest.get("version") != 1 or manifest.get("format") != "ply":
        raise ValueError("expected an Avatar Bundle v1 with splats.ply")
    payload = {}
    for name, key in (("splats.ply", "splats"), ("rig.gnmpack", "rig")):
        data = (source / name).read_bytes()
        if len(data) != manifest[key]["bytes"] or hashlib.sha256(data).hexdigest() != manifest[key]["sha256"]:
            raise ValueError(f"{name} does not match the manifest")
        payload[name] = data
    header, rows, props = read_ply(payload["splats.ply"])
    vertices, triangles = read_rig(payload["rig.gnmpack"])
    ids = studio_vertex_ids(model, triangles)
    position = rows[:, [props.index(a) for a in "xyz"]].astype(np.float64)
    dc_columns = [props.index(f"f_dc_{i}") for i in range(3)]
    labels = label_splats(position, vertices, triangles, ids, model)
    result = refine(sh_to_rgb(rows[:, dc_columns]), labels, references, overrides)
    splats = payload["splats.ply"]
    report = dict(result.report)
    if result.changed.any():
        updated = rows.copy()
        sel = np.flatnonzero(result.changed)
        updated[np.ix_(sel, dc_columns)] = rgb_to_sh(result.rgb[sel]).astype("<f4")
        report["splats"] = int(np.any(updated[:, dc_columns] != rows[:, dc_columns], axis=1).sum())
        splats = header + updated.astype("<f4").tobytes()
    manifest["splats"] = dict(bytes=len(splats), sha256=hashlib.sha256(splats).hexdigest())
    manifest["provenance"] = provenance(manifest["provenance"], report)
    dest.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=dest.parent) as tmp:
        out = Path(tmp) / "bundle"
        out.mkdir()
        (out / "splats.ply").write_bytes(splats)
        (out / "rig.gnmpack").write_bytes(payload["rig.gnmpack"])
        (out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
        out.rename(dest)
    return report


def load_model(models):
    """The verified GNM Head v4 OpenXR archive that defines the Studio topology."""
    verify_archives(models)
    return dict(np.load(Path(models) / "gnm_openxr_head.npz", allow_pickle=False))


def main(argv=None):
    parser = argparse.ArgumentParser(description="Refine skin colour in a Studio Head v4 bundle")
    parser.add_argument("bundle", type=Path)
    parser.add_argument("output", type=Path, help="new directory, never overwritten")
    parser.add_argument("--models", type=Path, required=True, help="local GNM v4_0 directory")
    parser.add_argument("--settings", default="{}", help="JSON object of skinRefinement overrides")
    args = parser.parse_args(argv)
    report = refine_bundle(args.bundle, args.output, load_model(args.models),
                           json.loads(args.settings))
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()

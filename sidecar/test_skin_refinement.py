"""Skin refinement on synthetic GNM Head v4-style heads generated in the test. No captures."""
import hashlib
import io
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import numpy as np
from PIL import Image
from scipy.spatial import cKDTree

from sidecar import skin_refinement as sr
from sidecar.head_glb import export, primitive_vertices, skin_faces
from sidecar.studio import OPENXR, build, rig

CENTER = np.array([0, .29, 0])
AXES = np.array([.078, .100, .095])
COMPLEXIONS = {"dark": (92, 62, 48), "medium": (176, 128, 100), "light": (226, 190, 170)}
BEARD = (34, 27, 24)


def ellipse(x, y, cx, cy, rx, ry):
    return ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 < 1


def synthetic_model(proportions=(1., 1., 1.)):
    """A frontal head surface with GNM Head v4 group names, in metres, +z facing forward."""
    axes = AXES * proportions
    u, v = np.meshgrid(np.linspace(-1.9, 1.9, 110), np.linspace(-1.1, 1.25, 90))
    u, v = u.ravel(), v.ravel()
    vertices = CENTER + np.column_stack((np.sin(u) * np.cos(v), np.sin(v), np.cos(u) * np.cos(v))) * axes
    i = np.arange(90 * 110).reshape(90, 110)
    a, b, c, d = i[:-1, :-1].ravel(), i[:-1, 1:].ravel(), i[1:, :-1].ravel(), i[1:, 1:].ravel()
    triangles = np.concatenate((np.column_stack((a, b, c)), np.column_stack((b, d, c))))
    x, y = ((vertices[:, :2] - CENTER[:2]) / proportions[:2] * 1000).T
    front = vertices[:, 2] > 0
    n = np.cross(vertices[triangles[:, 1]] - vertices[triangles[:, 0]],
                 vertices[triangles[:, 2]] - vertices[triangles[:, 0]])
    if np.mean(np.einsum("ij,ij->i", n, vertices[triangles].mean(1) - CENTER)) < 0:
        triangles = triangles[:, [0, 2, 1]]
    g = {}
    for side, name in ((1, "left"), (-1, "right")):
        g[f"{name}_eye"] = front & ellipse(x, y, 32 * side, 25, 11, 6)
        g[f"{name}_orbital_region"] = front & ellipse(x, y, 32 * side, 25, 22, 14) & ~g[f"{name}_eye"]
        g[f"{name}_brow_region"] = front & (np.abs(x - 32 * side) < 22) & (y > 39) & (y < 48)
        g[f"{name}_temple_region"] = front & (np.abs(x) > 48) & (np.abs(x) < 64) & (y > 22) & (y < 55) & (x * side > 0)
        g[f"{name}_cheek_region"] = front & (np.abs(x) > 20) & (np.abs(x) < 50) & (y > -25) & (y < 8) & (x * side > 0)
        g[f"{name}_infraorbital_region"] = front & (np.abs(x) > 15) & (np.abs(x) < 45) & (y >= 8) & (y < 11) & (x * side > 0)
        g[f"{name}_zygomatic_region"] = front & (np.abs(x) >= 50) & (np.abs(x) < 64) & (y > -5) & (y <= 22) & (x * side > 0)
        g[f"{name}_parotid_region"] = front & (np.abs(x) >= 50) & (np.abs(x) < 66) & (y > -45) & (y <= -5) & (x * side > 0)
    g["eyes"] = g["left_eye"] | g["right_eye"]
    g["middle_brow_region"] = front & (np.abs(x) < 10) & (y > 30) & (y < 48)
    g["forehead_region"] = front & (np.abs(x) < 48) & (y >= 48) & (y < 75)
    g["nose_region"] = front & (np.abs(x) < 14) & (y > -18) & (y <= 30) & ~g["middle_brow_region"]
    lips = front & ellipse(x, y, 0, -36, 25, 7)
    g["upper_lip"], g["lower_lip"] = lips & (y >= -36), lips & (y < -36)
    g["mouth_sock"] = front & ellipse(x, y, 0, -36, 10, 1.5)
    g["upper_lip_region"] = front & (np.abs(x) < 28) & (y > -36) & (y < -18) & ~g["nose_region"]
    g["lower_lip_region"] = front & (np.abs(x) < 28) & (y <= -36) & (y > -52)
    g["chin_region"] = front & (np.abs(x) < 28) & (y <= -52) & (y > -75)
    face = front & ellipse(x, y, 0, -2, 67, 79)
    taken = np.logical_or.reduce([g[k] for k in g if k.endswith("_region") or k.endswith("_lip")])
    free = face & ~taken & ~g["eyes"]
    g["forehead_region"] |= free & (y >= 48)
    for side, name in ((1, "left"), (-1, "right")):
        g[f"{name}_temple_region"] |= free & (y >= 22) & (y < 48) & (x * side > 0)
        g[f"{name}_cheek_region"] |= free & (y < 22) & (y > -52) & (x * side > 0)
    g["chin_region"] |= free & (y <= -52)
    g["ears"] = np.abs(x) > 74
    for name in ("teeth", "gums", "tongue"):
        g[name] = np.zeros(len(vertices), bool)
    g["eye_sockets"] = g["left_orbital_region"] | g["right_orbital_region"]
    regions = [k for k in g if k.endswith("_region")]
    g["hockey_mask"] = np.logical_or.reduce([g[k] for k in regions])
    g["skin"] = ~g["eyes"]
    g["skin_exterior"] = ~g["eyes"] & ~g["mouth_sock"]
    names = sorted(g)
    uv = np.column_stack(((u + 1.9) / 3.8, (v + 1.1) / 2.35))
    return dict(vertex_group_names=np.array(names), vertex_groups=np.stack([g[k] for k in names]).astype("f4"),
                triangles=triangles, triangle_uvs=uv[triangles].astype("f4"),
                template_vertex_positions=vertices.astype("f4"))


def studio_mesh(model):
    skin = skin_faces(model)
    first, first_index, _ = primitive_vertices(model, skin, True)
    second, second_index, _ = primitive_vertices(model, ~skin, False)
    ids = np.concatenate((first, second))
    tri = np.concatenate((first_index, second_index + len(first))).reshape(-1, 3)
    return model["template_vertex_positions"][ids].astype(np.float64), tri, ids


def sample_surface(model, count, seed=0):
    v = model["template_vertex_positions"].astype(np.float64)
    tri = model["triangles"]
    x, y = ((v - CENTER)[:, :2] * 1000).T
    keep = np.all((np.abs(x[tri]) < 72) & (v[tri, 2] > .02) & (np.abs(y[tri]) < 85), axis=1)
    tri = tri[keep]
    area = np.linalg.norm(np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]]), axis=1)
    rng = np.random.default_rng(seed)
    faces = rng.choice(len(tri), count, p=area / area.sum())
    r1, r2 = np.sqrt(rng.random(count)), rng.random(count)
    bary = np.column_stack((1 - r1, r1 * (1 - r2), r1 * r2))
    return np.einsum("ij,ijk->ik", bary, v[tri[faces]])


class Head:
    """A sampled synthetic head with known colour features."""

    def __init__(self, complexion, beard=False, count=36000, seed=0, proportions=(1., 1., 1.)):
        self.model = synthetic_model(proportions)
        self.vertices, self.tri, self.ids = studio_mesh(self.model)
        self.points = sample_surface(self.model, count, seed)
        self.labels = sr.label_splats(self.points, self.vertices, self.tri, self.ids, self.model)
        rng = np.random.default_rng(seed + 1)
        mm = (self.points - CENTER) * 1000
        x, y = mm[:, 0] / proportions[0], mm[:, 1] / proportions[1]
        normal_z = self.labels.normals[:, 2]
        base = np.array(COMPLEXIONS[complexion], np.float64)
        shade = 0.82 + 0.18 * np.clip(normal_z, 0, 1)
        rgb = base * shade[:, None]
        self.pores = rng.normal(0, 4.0, len(rgb)) * base.mean() / 140
        rgb += self.pores[:, None]
        self.wrinkle = (x > -40) & (x < 0) & (y > 55) & (y < 70)
        self.wrinkle_wave = np.sin(y / 4.0 * 2 * np.pi)
        rgb[self.wrinkle] -= (5 * (1 + self.wrinkle_wave[self.wrinkle]))[:, None] * base / base.mean()
        self.blotch = np.hypot(x + 34, y + 10) < 7
        self.blotch_ring = (np.hypot(x + 34, y + 10) > 11) & (np.hypot(x + 34, y + 10) < 16)
        rgb[self.blotch] *= [0.92, 0.84, 0.86]
        self.highlight = np.hypot(x - 12, y - 62) < 9
        self.highlight_ring = (np.hypot(x - 12, y - 62) > 13) & (np.hypot(x - 12, y - 62) < 18)
        rgb[self.highlight] += 55
        self.freckle = np.hypot(x - 30, y + 2) < 1.4
        rgb[self.freckle] *= 0.62
        self.hair = y > 72
        rgb[self.hair] = np.array(BEARD) + rng.normal(0, 6, (self.hair.sum(), 3))
        self.beard = np.zeros(len(rgb), bool)
        if beard:
            self.beard = (y < -45) | ((np.abs(x) > 40) & (y < -15))
            rgb[self.beard] = np.array(BEARD) + rng.normal(0, 8, (self.beard.sum(), 3))
        self.rgb = np.clip(rgb, 0, 255)
        self.x, self.y = x, y


def luma(rgb):
    return rgb @ sr.LUMA


def detail(rgb, points, mask, radius=2.0):
    """Standard deviation of luminance about a local 2 mm mean."""
    tree = cKDTree(points * 1000)
    ids = np.flatnonzero(mask)
    near = tree.query_ball_point(points[ids] * 1000, radius)
    l = luma(rgb)
    return np.std([l[i] - l[n].mean() for i, n in zip(ids, near)])


class Settings(unittest.TestCase):
    def test_defaults_match_the_specification(self):
        self.assertEqual(sr.settings(), dict(
            enabled=True, strength=1.0, preserveDetail=True, preserveComplexion=True, fineSigmaMm=1.35,
            fineNeighbors=24, broadSigmaMm=6.8, broadNeighbors=260, midFrequencyReduction=0.67,
            fineFrequencyReduction=0.16, chromaCorrection=0.38, luminanceCorrection=0.26,
            highlightCompression=22.0, noseStrength=0.64, aiReferenceRefinement=False))

    def test_invalid_settings_are_rejected(self):
        for bad in ({"strength": 1.5}, {"strength": -0.1}, {"fineNeighbors": 2.5}, {"enabled": 1},
                    {"blur": 1}, {"fineSigmaMm": 7.0}):
            with self.assertRaises(ValueError):
                sr.settings(bad)

    def test_ai_reference_refinement_fails_loudly(self):
        with self.assertRaisesRegex(sr.ProviderUnavailable, "provider unavailable"):
            sr.settings({"aiReferenceRefinement": True})

    def test_sh_dc_conversion_round_trips(self):
        rgb = np.array([[0, 127.5, 255]])
        np.testing.assert_allclose(sr.rgb_to_sh(rgb), [[-0.5 / sr.SH_C0, 0, 0.5 / sr.SH_C0]])
        np.testing.assert_allclose(sr.sh_to_rgb(sr.rgb_to_sh(rgb)), rgb)


class Refinement(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.heads = {name: Head(name) for name in COMPLEXIONS}
        cls.results = {name: sr.refine(h.rgb, h.labels) for name, h in cls.heads.items()}

    def test_blotches_even_out_for_every_complexion(self):
        for name, head in self.heads.items():
            after = self.results[name].rgb
            before_gap = luma(head.rgb[head.blotch_ring]).mean() - luma(head.rgb[head.blotch]).mean()
            after_gap = luma(after[head.blotch_ring]).mean() - luma(after[head.blotch]).mean()
            chroma_before = np.abs(sr.chroma(head.rgb[head.blotch]).mean(0) - sr.chroma(head.rgb[head.blotch_ring]).mean(0)).sum()
            chroma_after = np.abs(sr.chroma(after[head.blotch]).mean(0) - sr.chroma(after[head.blotch_ring]).mean(0)).sum()
            self.assertLess(after_gap, 0.75 * before_gap, name)
            self.assertLess(chroma_after, 0.8 * chroma_before, name)

    def test_complexion_is_preserved_and_dark_skin_is_not_lightened(self):
        for name, head in self.heads.items():
            result = self.results[name]
            rows = result.changed
            np.testing.assert_allclose(result.rgb[rows].mean(0), head.rgb[rows].mean(0), atol=0.6, err_msg=name)
            undertone_before = sr.chroma(head.rgb[rows]).mean(0)
            undertone_after = sr.chroma(result.rgb[rows]).mean(0)
            np.testing.assert_allclose(undertone_after, undertone_before, atol=0.6, err_msg=name)
        dark = self.heads["dark"]
        self.assertLessEqual(luma(self.results["dark"].rgb).mean(), luma(dark.rgb).mean() + 0.05)
        order = [luma(self.results[n].rgb[self.results[n].changed]).mean() for n in ("dark", "medium", "light")]
        self.assertEqual(order, sorted(order))

    def test_pores_and_fine_wrinkles_survive(self):
        for name, head in self.heads.items():
            after = self.results[name].rgb
            cheek = (head.labels.geometric > 0.99) & ~head.blotch & ~head.blotch_ring & ~head.freckle
            cheek &= (np.abs(head.x) > 22) & (np.abs(head.x) < 46) & (head.y > -22) & (head.y < 5)
            self.assertGreater(detail(after, head.points, cheek), 0.75 * detail(head.rgb, head.points, cheek), name)
            w = head.wrinkle & (head.labels.geometric > 0.5)
            amplitude = lambda rgb: np.polyfit(head.wrinkle_wave[w], luma(rgb[w]), 1)[0]
            self.assertGreater(abs(amplitude(after)), 0.6 * abs(amplitude(head.rgb)), name)
            self.assertGreater(self.results[name].report["detailRetention"], 0.8, name)

    def test_highlights_are_compressed(self):
        head = self.heads["medium"]
        for complexion in (True, False):
            after = sr.refine(head.rgb, head.labels, overrides={"preserveComplexion": complexion}).rgb
            before_peak = luma(head.rgb[head.highlight]).mean() - luma(head.rgb[head.highlight_ring]).mean()
            after_peak = luma(after[head.highlight]).mean() - luma(after[head.highlight_ring]).mean()
            self.assertLess(after_peak, before_peak - 8)
            self.assertGreater(after_peak, 0.3 * before_peak)

    def test_distinctive_freckle_is_kept(self):
        head = self.heads["light"]
        after = self.results["light"].rgb
        near = (np.hypot(head.x - 30, head.y + 2) > 3) & (np.hypot(head.x - 30, head.y + 2) < 6)
        contrast = lambda rgb: luma(rgb[near]).mean() - luma(rgb[head.freckle]).mean()
        self.assertGreater(contrast(after), 0.8 * contrast(head.rgb))

    def test_eyes_lips_brows_and_hairline_are_untouched(self):
        for name, head in self.heads.items():
            groups = sr._groups(head.model)
            ids = head.ids[cKDTree(head.vertices).query(head.points)[1]]
            protected = np.logical_or.reduce([groups[g][ids] for g in sr.PROTECTED])
            after = self.results[name].rgb
            self.assertTrue(np.array_equal(after[protected], head.rgb[protected]), name)
            hair_change = np.abs(after[head.hair] - head.rgb[head.hair])
            self.assertLess(hair_change.max(), 2.0, name)
            self.assertLess(hair_change.mean(), 0.05, name)
            self.assertEqual(self.results[name].changed[protected].sum(), 0)

    def test_beard_boundary_is_protected_without_a_halo(self):
        head = Head("dark", beard=True)
        after = sr.refine(head.rgb, head.labels).rgb
        change = np.abs(after - head.rgb).max(1)
        self.assertLess(change[head.beard].max(), 1.0)
        tree = cKDTree(head.points[head.beard] * 1000)
        ring = ~head.beard & (tree.query(head.points * 1000)[0] < 3) & (head.labels.geometric > 0.5)
        self.assertGreater(ring.sum(), 50)
        self.assertGreater(luma(after[ring]).mean(), luma(head.rgb[ring]).mean() - 2.0)

    def test_different_facial_proportions(self):
        head = Head("medium", proportions=(1.12, 0.9, 1.0), seed=3)
        result = sr.refine(head.rgb, head.labels)
        self.assertGreater(result.changed.sum(), 1000)
        before_gap = luma(head.rgb[head.blotch_ring]).mean() - luma(head.rgb[head.blotch]).mean()
        after_gap = luma(result.rgb[head.blotch_ring]).mean() - luma(result.rgb[head.blotch]).mean()
        self.assertLess(after_gap, 0.75 * before_gap)

    def test_nose_uses_reduced_strength(self):
        head = self.heads["medium"]
        target = np.array(COMPLEXIONS["medium"], np.float64)
        rgb = np.tile(target + [12, -4, -8], (len(head.rgb), 1))
        result = sr.refine(rgb, head.labels, references={k: target for k in sr.REFERENCES},
                           overrides={"preserveComplexion": False, "midFrequencyReduction": 0,
                                      "fineFrequencyReduction": 0, "highlightCompression": 0})
        g = head.labels.geometric
        step = np.abs(result.rgb - rgb)[:, 0] / np.maximum(g, 1e-9)
        nose = (head.labels.nose > 0.99) & (g > 0.5)
        cheek = (g > 0.5) & (head.labels.nose == 0) & (np.abs(head.x) > 20) & (head.y < 10)
        self.assertGreater(nose.sum(), 100)
        self.assertAlmostEqual(np.median(step[nose]) / np.median(step[cheek]), 0.64, delta=0.03)

    def test_waxy_results_are_rejected(self):
        head = self.heads["medium"]
        with self.assertRaises(sr.RejectedRefinement):
            sr.refine(head.rgb, head.labels, overrides={"fineFrequencyReduction": 1.0})

    def test_deterministic(self):
        head = self.heads["medium"]
        a, b = sr.refine(head.rgb, head.labels), sr.refine(head.rgb, head.labels)
        self.assertTrue(np.array_equal(a.rgb, b.rgb))
        self.assertEqual(a.report, b.report)

    def test_zero_strength_and_disabled_are_identity(self):
        head = self.heads["light"]
        for overrides in ({"strength": 0.0}, {"enabled": False}):
            result = sr.refine(head.rgb, head.labels, overrides=overrides)
            self.assertTrue(np.array_equal(result.rgb, head.rgb))
            self.assertFalse(result.changed.any())
            self.assertEqual(sr.provenance("p", result.report), "p")

    def test_strength_scales_the_change(self):
        head = self.heads["medium"]
        half = sr.refine(head.rgb, head.labels, overrides={"strength": 0.5}).rgb - head.rgb
        full = self.results["medium"].rgb - head.rgb
        self.assertAlmostEqual(np.abs(half).sum() / np.abs(full).sum(), 0.5, delta=0.05)


def camera_view(model, yaw, gain, colours, size=640, focal=2000):
    """Project the synthetic head into a perspective photograph with a per-view exposure."""
    v = model["template_vertex_positions"].astype(np.float64) - CENTER
    c, s = np.cos(np.radians(yaw)), np.sin(np.radians(yaw))
    w = v @ np.array([[c, 0, -s], [0, 1, 0], [s, 0, c]]).T
    xyz = np.column_stack((w[:, 0], -w[:, 1], 0.6 - w[:, 2]))
    xy = focal * xyz[:, :2] / xyz[:, 2:] + size / 2
    from sidecar.head_glb import normals
    facing = -(xyz / np.linalg.norm(xyz, axis=1, keepdims=True) * normals(xyz, model["triangles"])).sum(1) > 0.05
    grid = np.stack(np.meshgrid(np.arange(size), np.arange(size)), -1).reshape(-1, 2)
    distance, nearest = cKDTree(xy[facing]).query(grid)
    photo = np.where(distance[:, None] < 6, colours[facing][nearest] * gain, 0)
    return xyz, xy, np.clip(photo, 0, 255).astype(np.uint8).reshape(size, size, 3)


class MultiView(unittest.TestCase):
    def setUp(self):
        self.model = synthetic_model()
        groups = sr._groups(self.model)
        self.truth = dict(forehead=(200, 150, 120), left_cheek=(186, 136, 108), right_cheek=(184, 138, 110),
                          temples=(190, 142, 114), nose=(196, 140, 112))
        colours = np.tile(np.array([170., 130, 105]), (len(groups["skin"]), 1))
        for name, members in sr.REFERENCES.items():
            colours[np.logical_or.reduce([groups[m] for m in members])] = self.truth[name]
        y = (self.model["template_vertex_positions"][:, 1] - CENTER[1]) * 1000
        top = groups["forehead_region"] & (y > 66)
        colours[top] = BEARD
        self.colours = colours

    def references(self, gains):
        views = [camera_view(self.model, yaw, gain, self.colours) for yaw, gain in zip((0, 30, -30), gains)]
        fit = dict(xyz=np.stack([v[0] for v in views])[None, :, None], xy=np.stack([v[1] for v in views])[None, :, None])
        return sr.photo_references(self.model, fit, [v[2] for v in views])

    def test_registered_views_recover_each_region(self):
        references = self.references((1, 1, 1))
        for name, value in self.truth.items():
            np.testing.assert_allclose(references[name], value, atol=3, err_msg=name)

    def test_views_blend_by_visibility_and_angle(self):
        references = self.references((1.0, 1.08, 0.92))
        for name, value in self.truth.items():
            self.assertLess(np.abs(references[name] - np.array(value)).max(), 0.08 * max(value), name)

    def test_view_seam_is_reduced_with_photo_references(self):
        head = Head("medium")
        references = {k: np.array(COMPLEXIONS["medium"]) * 0.97 for k in sr.REFERENCES}
        rgb = head.rgb.copy()
        seam = head.x > 0
        rgb[seam] += [9, -2, -6]
        result = sr.refine(rgb, head.labels, references=references)
        cheeks = (head.labels.geometric > 0.9) & (np.abs(head.x) > 20) & (np.abs(head.x) < 45) & (head.y > -20) & (head.y < 5)
        gap = lambda c: np.abs(c[cheeks & seam].mean(0) - c[cheeks & ~seam].mean(0)).sum()
        self.assertLess(gap(result.rgb), 0.75 * gap(rgb))
        self.assertEqual(result.report["references"], "photographs")

    def test_missing_view_is_an_error(self):
        view = camera_view(self.model, 0, 1, self.colours)
        fit = dict(xyz=view[0][None, None, None], xy=view[1][None, None, None])
        with self.assertRaises(ValueError):
            sr.photo_references(self.model, fit, [view[2], view[2]])


def head_archive(model):
    """Expression and skeleton fields needed by head_glb.export for the synthetic topology."""
    n = len(model["template_vertex_positions"])
    weights = np.zeros((4, n), "f4")
    weights[1] = 1
    return dict(model, expression_names=np.array(OPENXR),
                joint_names=np.array(["neck", "head", "left_eye", "right_eye"]),
                joint_parent_indices=np.array([-1, 0, 1, 1]), skinning_weights=weights,
                expression_basis=np.zeros((68, n, 3), "f4"))


def atlas(size=512):
    """Medium complexion with a low-frequency blotch and pore noise in UV space."""
    rng = np.random.default_rng(5)
    u, v = np.meshgrid(np.linspace(0, 1, size), np.linspace(0, 1, size))
    rgb = np.ones((size, size, 3)) * COMPLEXIONS["medium"]
    rgb *= 1 - 0.1 * np.exp(-(((u - 0.38) / 0.03) ** 2 + ((v - 0.45) / 0.03) ** 2))[..., None]
    rgb += rng.normal(0, 3, (size, size, 1))
    buffer = io.BytesIO()
    Image.fromarray(np.clip(rgb, 0, 255).astype(np.uint8)).save(buffer, format="PNG")
    return buffer.getvalue()


def write_bundle(folder, model, rgb_seed=0, count=40000):
    """A Studio-layout Avatar Bundle v1 from the synthetic head, written like studio.build."""
    vertices, tri, ids = studio_mesh(model)
    n = len(vertices)
    pack = rig(vertices.astype("f4"), tri, np.array([[0, .13, 0], [0, .21, 0], [.03, .3, .09], [-.03, .3, .09]]),
               np.zeros((n, 4), int), np.tile([1., 0, 0, 0], (n, 1)), np.zeros((68, n, 3)))
    head = Head("medium", count=count, seed=rgb_seed)
    p = head.points
    scale = np.full((len(p), 3), np.log(.0007))
    rot = np.tile([1., 0, 0, 0], (len(p), 1))
    rows = np.column_stack([p, sr.rgb_to_sh(head.rgb), np.random.default_rng(9).normal(0, .1, (len(p), 9)),
                            np.full(len(p), 2.0), scale, rot]).astype("<f4")
    header = "ply\nformat binary_little_endian 1.0\nelement vertex %d\n" % len(p)
    header += "".join(f"property float {name}\n" for name in
                      ["x", "y", "z", "f_dc_0", "f_dc_1", "f_dc_2"] + [f"f_rest_{i}" for i in range(9)]
                      + ["opacity", "scale_0", "scale_1", "scale_2", "rot_0", "rot_1", "rot_2", "rot_3"])
    splats = header.encode() + b"end_header\n" + rows.tobytes()
    folder.mkdir(parents=True)
    entry = lambda data: dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
    (folder / "splats.ply").write_bytes(splats)
    (folder / "rig.gnmpack").write_bytes(pack)
    manifest = dict(version=1, source="prebuilt", format="ply", upAxis="y-up", shDegree=1, splatCount=len(p),
                    provenance="Synthetic test head.", rig=entry(pack), splats=entry(splats),
                    alignment=dict(scale=1, rotation=dict(x=0, y=0, z=0, w=1), translation=dict(x=0, y=0, z=0)),
                    targets=dict(standalone=dict(backend="metal", splatBudget=400000, shDegree=1)))
    (folder / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")


class Bundle(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temp = TemporaryDirectory()
        cls.root = Path(cls.temp.name)
        cls.model = synthetic_model()
        write_bundle(cls.root / "source", cls.model)
        cls.report = sr.refine_bundle(cls.root / "source", cls.root / "refined", cls.model)

    @classmethod
    def tearDownClass(cls):
        cls.temp.cleanup()

    def payload(self, name):
        folder = self.root / name
        manifest = json.loads((folder / "manifest.json").read_text())
        header, rows, props = sr.read_ply((folder / "splats.ply").read_bytes())
        return manifest, header, rows, props, (folder / "rig.gnmpack").read_bytes()

    def test_geometry_rig_and_attributes_are_preserved(self):
        m0, h0, r0, p0, rig0 = self.payload("source")
        m1, h1, r1, p1, rig1 = self.payload("refined")
        self.assertEqual(rig0, rig1)
        self.assertEqual(p0, p1)
        dc = [p0.index(f"f_dc_{i}") for i in range(3)]
        others = [i for i in range(len(p0)) if i not in dc]
        self.assertTrue(np.array_equal(r0[:, others].view("<u4"), r1[:, others].view("<u4")))
        self.assertFalse(np.array_equal(r0[:, dc], r1[:, dc]))
        untouched = np.all(r0[:, dc] == r1[:, dc], axis=1)
        self.assertEqual(int((~untouched).sum()), self.report["splats"])
        for key in ("version", "source", "format", "upAxis", "shDegree", "splatCount", "alignment", "targets", "rig"):
            self.assertEqual(m0[key], m1[key], key)

    def test_no_additional_mobile_rendering_cost(self):
        m0, h0, r0, _, _ = self.payload("source")
        m1, h1, r1, _, _ = self.payload("refined")
        self.assertEqual(h0, h1)
        self.assertEqual(r0.shape, r1.shape)
        self.assertEqual(m0["splats"]["bytes"], m1["splats"]["bytes"])
        self.assertEqual(sorted(p.name for p in (self.root / "refined").iterdir()),
                         ["manifest.json", "rig.gnmpack", "splats.ply"])

    def test_manifest_checksums_and_provenance_are_regenerated(self):
        m1 = self.payload("refined")[0]
        for key, name in (("splats", "splats.ply"), ("rig", "rig.gnmpack")):
            data = (self.root / "refined" / name).read_bytes()
            self.assertEqual(m1[key], dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest()))
        self.assertNotEqual(m1["splats"]["sha256"], self.payload("source")[0]["splats"]["sha256"])
        self.assertTrue(m1["provenance"].startswith("Synthetic test head. Skin refinement v1: strength 1.00"))
        self.assertLessEqual(len(m1["provenance"]), 512)
        self.assertEqual(set(m1), set(self.payload("source")[0]))

    def test_deterministic_bundle(self):
        sr.refine_bundle(self.root / "source", self.root / "again", self.model)
        for name in ("splats.ply", "manifest.json"):
            self.assertEqual((self.root / "refined" / name).read_bytes(), (self.root / "again" / name).read_bytes())

    def test_zero_strength_is_byte_identical(self):
        sr.refine_bundle(self.root / "source", self.root / "zero", self.model, {"strength": 0.0})
        for name in ("splats.ply", "rig.gnmpack", "manifest.json"):
            self.assertEqual((self.root / "source" / name).read_bytes(), (self.root / "zero" / name).read_bytes(), name)

    def test_refuses_corrupt_or_existing_outputs(self):
        with self.assertRaises(FileExistsError):
            sr.refine_bundle(self.root / "source", self.root / "refined", self.model)
        bad = self.root / "corrupt"
        write_bundle(bad, self.model, count=2000)
        data = bytearray((bad / "splats.ply").read_bytes())
        data[-1] ^= 1
        (bad / "splats.ply").write_bytes(bytes(data))
        with self.assertRaises(ValueError):
            sr.refine_bundle(bad, self.root / "corrupt-out", self.model)

    def test_non_studio_rig_is_rejected(self):
        vertices, tri, ids = studio_mesh(self.model)
        with self.assertRaises(ValueError):
            sr.studio_vertex_ids(self.model, tri[::-1])


def studio_head(path, model):
    vertices = model["template_vertex_positions"]
    export(path, vertices, np.array([[0, .13, 0], [0, .21, 0], [.03, .3, .09], [-.03, .3, .09]]),
           model, atlas(), skin_faces(model), np.full((len(vertices), 3), 0.5))


class StudioStage(unittest.TestCase):
    def test_build_refines_only_skin_colour_before_serialization(self):
        model = head_archive(synthetic_model())
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            studio_head(root / "head.glb", model)
            build(root / "head.glb", root / "plain", 60000)
            build(root / "head.glb", root / "zero", 60000, skin=dict(model=model, settings={"strength": 0.0}))
            build(root / "head.glb", root / "refined", 60000, skin=dict(model=model))
            plain = (root / "plain/bundle/splats.ply").read_bytes()
            self.assertEqual(plain, (root / "zero/bundle/splats.ply").read_bytes())
            manifest = json.loads((root / "refined/bundle/manifest.json").read_text())
            refined = (root / "refined/bundle/splats.ply").read_bytes()
            self.assertEqual(manifest["splats"], dict(bytes=len(refined), sha256=hashlib.sha256(refined).hexdigest()))
            self.assertIn("Skin refinement v1", manifest["provenance"])
            self.assertEqual((root / "plain/bundle/rig.gnmpack").read_bytes(), (root / "refined/bundle/rig.gnmpack").read_bytes())
            _, a, props = sr.read_ply(plain)
            _, b, _ = sr.read_ply(refined)
            dc = [props.index(f"f_dc_{i}") for i in range(3)]
            others = [i for i in range(len(props)) if i not in dc]
            self.assertTrue(np.array_equal(a[:, others].view("<u4"), b[:, others].view("<u4")))
            changed = np.any(a[:, dc] != b[:, dc], axis=1)
            self.assertGreater(changed.sum(), 1000)
            oral = len(a) - 60000 // 9
            self.assertFalse(changed[oral:].any())


if __name__ == "__main__":
    import sys
    if len(sys.argv) == 2 and not sys.argv[1].startswith("-"):
        destination = Path(sys.argv[1])
        model = head_archive(synthetic_model())
        with TemporaryDirectory() as tmp:
            studio_head(Path(tmp) / "head.glb", model)
            build(Path(tmp) / "head.glb", destination, 60000, skin=dict(model=model))
    else:
        unittest.main()

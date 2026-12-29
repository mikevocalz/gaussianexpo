"""Three-view visibility-weighted GNM texture acquisition and GLB packaging."""

import ctypes as ct
from pathlib import Path
import sys, hashlib
from gnm_head import verify_archives
import cv2
import numpy as np
from PIL import Image, ImageOps
from head_glb import normals, export


def raster(corners, w, h):
    lib = ct.CDLL(str(Path(__file__).with_name("coverage.so").resolve()))
    lib.raster.restype = None
    corners = np.ascontiguousarray(corners, "<f4")
    if (
        corners.shape[1:] != (3, 3)
        or not np.isfinite(corners).all()
        or np.max(np.abs(corners)) > 1e6
    ):
        raise ValueError("Invalid projection")
    ids = np.full((h, w), -1, "i4")
    pix = np.zeros((h, w, 4), "f4")
    lib.raster(
        w, h, len(corners), *[ct.c_void_p(a.ctypes.data) for a in (corners, ids, pix)]
    )
    return ids, pix


def unit(x):
    return x / np.maximum(np.linalg.norm(x, axis=-1, keepdims=True), 1e-9)


def sample(src, xy):
    return cv2.remap(
        src, xy.reshape(-1, 1, 2).astype("f4"), None, cv2.INTER_LINEAR
    ).reshape(len(xy), -1)


def surface(model, fit, paths, extra=None, size=2048):
    template = model["template_vertex_positions"]
    tri = model["triangles"]
    groups = dict(zip(model["vertex_group_names"], model["vertex_groups"]))
    skin = groups["skin"][tri].min(1) > 0.5
    # Split the oral cavity away from the photographic skin. No dental pixels on inner lips.
    sock = groups["mouth_sock"][tri].mean(1) > 0.55
    skin &= ~sock
    uv = model["triangle_uvs"][skin].copy()
    uv[:, :, 1] = 1 - uv[:, :, 1]
    uv = uv * size - 0.5
    faces, pix = raster(np.dstack((uv, np.zeros(uv.shape[:2], "f4"))), size, size)
    y, x = np.where(faces >= 0)
    verts = tri[skin][faces[y, x]]
    bary = pix[y, x, 1:]
    del pix, faces
    tex = np.zeros((size, size, 3), "f4")
    W = np.zeros((len(y), 1), "f4")
    accum = np.zeros((len(y), 3), "f4")
    views = [(fit, i, path, False) for i, path in enumerate(paths)]
    if extra:
        aux, additional = extra
        views.extend((aux, i, path, True) for i, path in enumerate(additional))
    for fit, i, path, supplement in views:
        im = np.asarray(ImageOps.exif_transpose(Image.open(path)).convert("RGB"))
        if hashlib.sha256(im.tobytes()).hexdigest() != fit["sources"][i]:
            raise ValueError("View content or order differs from fit")
        h, w = im.shape[:2]
        xyz = fit["xyz"][0, i, 0]
        xy = fit["xy"][0, i, 0]
        print("view", i, "center", xyz.mean(0), "bounds", xy.min(0), xy.max(0))
        z = xyz[:, 2]
        if z.min() <= 0:
            raise ValueError("Expected positive camera depth")
        ids, depth = raster(np.column_stack((xy, z))[tri], w, h)
        depth[ids < 0, 0] = 1000
        normal = normals(xyz, tri)
        score = np.maximum(0, -(unit(xyz) * normal).sum(1))
        # Boundary coverage uses the nearest depth of the projected surface.
        for start in range(0, len(y), 24000):
            sl = slice(start, start + 24000)

            def interp(values):
                return np.einsum("ij,ijk->ik", bary[sl], values[verts[sl]])

            xy0 = interp(xy)
            z0 = interp(z[:, None])
            f = interp(score[:, None])
            d = sample(depth[:, :, 0], xy0)
            visible = (np.abs(d - z0) < 0.0025) & (f > 0.08)
            color = sample(im, xy0).astype("f4")
            weight = visible * f**4
            if supplement:
                # Additional camera fits can only contribute on the crown and under the jaw.
                height = interp(template)[:, 1:2]
                mask = np.maximum((height - 0.364) / 0.022, (0.212 - height) / 0.026)
                weight *= 0.65 * np.clip(mask, 0, 1)
            elif i == 0:
                weight *= 1.4
            accum[sl] += color * weight
            W[sl] += weight
    valid = W[:, 0] > 0.0001
    print("observed atlas fraction", valid.mean())
    if valid.mean() < 0.2:
        raise ValueError("Insufficient visible face area")
    tex[y[valid], x[valid]] = accum[valid] / W[valid]
    # Normalize a mip pyramid by coverage so unobserved texels inherit
    # local color without introducing black fringes. Keep measured detail.
    confidence = np.zeros((size, size), "f4")
    confidence[y[valid], x[valid]] = np.minimum(1, W[valid, 0] * 90)
    # Transfer low-confidence color across UV island seams by 3D distance.
    from scipy.spatial import cKDTree

    rest = model["template_vertex_positions"]
    loc = np.einsum("ij,ijk->ik", bary, rest[verts])
    weak = np.flatnonzero(confidence[y, x] < 1)
    donors = np.flatnonzero(confidence[y, x] >= 1)[::4]
    if len(donors) < 16:
        raise ValueError("Insufficient reliable texels")
    tree = cKDTree(loc[donors])
    for start in range(0, len(weak), 24000):
        batch = weak[start : start + 24000]
        _, idx = tree.query(loc[batch], k=16, eps=0.35)
        src = donors[idx]
        predicted = tex[y[src], x[src]].mean(1)
        alpha = confidence[y[batch], x[batch], None]
        tex[y[batch], x[batch]] = tex[y[batch], x[batch]] * alpha + predicted * (
            1 - alpha
        )
        confidence[y[batch], x[batch]] = 1
    levels = [(tex * confidence[:, :, None], confidence)]
    while levels[-1][0].shape[0] > 2:
        levels.append(tuple(cv2.pyrDown(a) for a in levels[-1]))
    result = np.broadcast_to(accum.sum(0) / W.sum(), levels[-1][0].shape).copy()
    for values, certainty in reversed(levels):
        result = cv2.resize(result, values.shape[:2][::-1])
        mix = np.clip(certainty * 5, 0, 1)[:, :, None]
        result = (
            result * (1 - mix) + values / np.maximum(1e-8, certainty[:, :, None]) * mix
        )
    tex = result
    color = np.tile(np.array([50, 21, 24], "f4"), (len(rest), 1))
    for name, rgb in [
        ("gums", [129, 67, 65]),
        ("teeth", [220, 207, 186]),
        ("tongue", [153, 72, 71]),
        ("eyes", [190, 171, 151]),
        ("irises", [54, 32, 20]),
        ("pupils", [19, 12, 11]),
    ]:
        color[groups[name] > 0.5] = rgb
    eye = groups["eye_exteriors"] > 0.5
    centers = model["template_joint_positions"][np.where(rest[:, 0] > 0, 2, 3)]
    rad = np.linalg.norm(rest[:, :2] - centers[:, :2], axis=1)
    color[eye & (rad < 0.0065)] = [54, 30, 20]
    color[eye & (rad < 0.0035)] = [16, 10, 10]
    return np.clip(tex, 0, 255).astype("u1"), skin, color / 255


def animation():
    t = np.arange(0, 181, dtype="f4") / 30

    def step(x):
        x = np.clip(x, 0, 1)
        return x * x * (3 - 2 * x)

    def cue(a, b, c, d):
        return step((t - a) / (b - a)) * (1 - step((t - c) / (d - c)))

    anim = np.zeros((len(t), 68), "f4")
    anim[:, 12:14] = (cue(0.36, 0.46, 0.52, 0.68) + cue(4.77, 4.88, 4.94, 5.08))[
        :, None
    ]
    anim[:, 32:34] = 0.51 * cue(0.87, 1.67, 2.13, 2.98)[:, None]
    anim[:, 4:6] = 0.31 * cue(0.87, 1.67, 2.13, 2.98)[:, None]
    anim[:, 24] = 0.17 * cue(1.25, 1.82, 2.2, 2.94) + 0.45 * cue(3.18, 3.73, 4.02, 4.54)
    anim[:, 61:63] = 0.22 * cue(1.15, 1.72, 2.15, 2.8)[:, None]
    anim[:, 63] = 0.19 * cue(3.65, 3.91, 4.02, 4.28)
    return t, anim


def main(folder, fit_path, out, paths):
    verify_archives(folder)
    extra = None
    if "--extra" in paths:
        split = paths.index("--extra")
        aux = dict(np.load(paths[split + 1], allow_pickle=False))
        extra = (aux, paths[split + 2 :])
        if len(extra[1]) != len(aux["sources"]):
            raise ValueError("Incorrect supplemental view count")
        paths = paths[:split]
    base = np.load(folder / "gnm_head.npz", allow_pickle=False)
    xr = dict(np.load(folder / "gnm_openxr_head.npz", allow_pickle=False))
    for k in (
        "triangles",
        "template_vertex_positions",
        "skinning_weights",
        "template_joint_positions",
        "triangle_uvs",
    ):
        if not np.array_equal(base[k], xr[k]):
            raise ValueError("Topology mismatch: " + k)
    fit = dict(np.load(fit_path, allow_pickle=False))
    identity = fit["identity"].reshape(-1, 253)
    if len(identity) != 1 or len(paths) != fit["xy"].shape[1]:
        raise ValueError("Expected one identity and aligned views")
    v = base["template_vertex_positions"] + np.einsum(
        "i,ijk->jk", identity[0], base["vertex_identity_basis"]
    )
    j = base["template_joint_positions"] + np.einsum(
        "i,ijk->jk", identity[0], base["joint_identity_basis"]
    )
    tex, skin, color = surface(xr, fit, paths, extra)
    ok, png = cv2.imencode(".png", tex[:, :, ::-1])
    if not ok:
        raise ValueError("Atlas encode failed")
    export(out, v, j, xr, png.tobytes(), skin, color, animation())


if __name__ == "__main__":
    main(Path(sys.argv[1]), sys.argv[2], sys.argv[3], sys.argv[4:])

"""Offline adapters for already-loaded Google GNM Head v4 predictors."""
from dataclasses import dataclass
from hashlib import sha256
from pathlib import Path

import numpy as np

DIGESTS = {
    "gnm_head.npz": "89bfb586614cf9baf7afbbe552877d6e96ea9d1877117fb8d01ebca0b0a2fc44",
    "gnm_openxr_head.npz": "92b12b276fa9612c529ff58ff68847691ba31ec3551f498f8f7e32a5dc544229",
}


def verify_archives(directory):
    for name, expected in DIGESTS.items():
        digest = sha256()
        with (Path(directory) / name).open("rb") as src:
            for block in iter(lambda: src.read(1048576), b""):
                digest.update(block)
        if digest.hexdigest() != expected:
            raise ValueError(f"GNM v4_0 checksum mismatch for {name}")


def checked(value, shape):
    a = np.array(value, dtype=np.float32, copy=True)
    if a.shape != shape or not np.isfinite(a).all():
        raise ValueError(f"Expected finite {shape}, got {a.shape}")
    a.flags.writeable = False
    return a


@dataclass(frozen=True)
class Observation:
    identity: np.ndarray
    expression: np.ndarray
    rotations: np.ndarray
    translation: np.ndarray
    landmarks: np.ndarray
    sigmas: np.ndarray


def observe(rgb, *, detector, glr, gmr, camera):
    """Run one portrait with the camera-aware GMR signature. No model loaders."""
    if rgb.dtype != np.uint8 or rgb.ndim != 3 or rgb.shape[2] != 3 or not rgb.size:
        raise ValueError("Expected a nonempty RGB uint8 image")
    boxes = detector.predict_from_image(rgb)
    if len(boxes) != 1:
        raise ValueError("Expected exactly one face")
    points = glr.predict_from_image(rgb, roi=glr.roi_from_box(boxes[0]))
    roi = gmr.roi_from_box(boxes[0])
    prediction = gmr.predict_from_rois([rgb], [roi], camera_to_image=camera.crop([roi]))
    sigma = np.asarray(points.image_sigmas[0])
    if sigma.shape not in ((729, 1), (729, 2)) or (sigma < 0).any():
        raise ValueError("Invalid per-landmark uncertainty")
    return Observation(
        checked(prediction.identity[0], (253,)),
        checked(prediction.expression[0], (383,)),
        checked(prediction.rotations[0], (4, 3)),
        checked(prediction.translation[0], (3,)),
        checked(points.image_coordinates[0], (729, 2)),
        checked(sigma, sigma.shape),
    )


def evaluate_views(head, observations, shared_identity):
    """Use one fitted identity for all poses. Keep each view's expression separate."""
    identity = checked(shared_identity, (253,))
    return [head(identity=identity, expression=checked(o.expression, (383,)),
                 rotations=checked(o.rotations, (4, 3)), translation=checked(o.translation, (3,)))
            for o in observations]


def export_openxr(conversion, expression):
    values = np.asarray(expression)
    if values.ndim == 0 or values.shape[-1] != 383:
        raise ValueError("Expected Head PCA coefficients, not tracker channels")
    result = conversion.pca_to_openxr(checked(values, values.shape))
    return checked(result, values.shape[:-1] + (68,))


def udim_tiles(triangle_uvs_udim):
    """Resolve boundary vertices by triangle centroid and reject seam crossings."""
    uv = np.asarray(triangle_uvs_udim, dtype=np.float64)
    if uv.ndim != 3 or uv.shape[1:] != (3, 2) or not np.isfinite(uv).all():
        raise ValueError("Expected finite per-corner UVs")
    tile = np.floor(uv.mean(axis=1))
    local = uv - tile[:, None, :]
    if ((tile[:, 1] != 0).any() or (tile[:, 0] < 0).any() or (tile[:, 0] > 6).any()
            or (local < -1e-6).any() or (local > 1.000001).any()):
        raise ValueError("Triangle crosses tiles or falls outside GNM Head layout")
    return 1001 + tile[:, 0].astype(np.int32)

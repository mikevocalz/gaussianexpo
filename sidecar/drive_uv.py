"""GNM analogue of FlexAvatar++ eq. 12. For offline evaluation only."""
import argparse
import ctypes
from pathlib import Path
import numpy as np


def conditioning(head, controls, pose, size=128):
    if (controls.shape != (68,) or pose.shape != (12,) or not 8 <= size <= 1024
            or not np.isfinite(controls).all() or not np.isfinite(pose).all()):
        raise ValueError("Expected 68 OpenXR controls and 12 neck/jaw/eye axis angles")
    attributes, triangles = head.parts[0]
    uv = attributes["TEXCOORD_0"][triangles]
    if not ((uv >= 0) & (uv <= 1)).all():
        raise ValueError("Expected a single UV tile")
    corners = np.ascontiguousarray(
        np.dstack([uv * size - .5, np.zeros(uv.shape[:2])]), dtype="<f4"
    )
    ids = np.full((size, size), -1, "i4")
    pixels = np.zeros((size, size, 4), "f4")
    lib = ctypes.CDLL(str(Path(__file__).with_name("coverage.so").resolve()))
    lib.raster.restype = None
    lib.raster(size, size, len(corners),
               *(ctypes.c_void_p(a.ctypes.data) for a in (corners, ids, pixels)))
    mask = ids >= 0
    indices = triangles[ids[mask]]
    delta = np.einsum("i,ijk->jk", controls, head.basis)
    signal = np.zeros((size, size, 15), "f4")
    signal[mask, :3] = np.einsum("ij,ijk->ik", pixels[mask, 1:], delta[indices])
    signal[:, :, 3:] = pose
    return signal, mask


if __name__ == "__main__":
    from studio import Head
    parser = argparse.ArgumentParser()
    parser.add_argument("head")
    parser.add_argument("motion", help="NPZ with controls[68] and pose[12] in radians")
    parser.add_argument("output")
    args = parser.parse_args()
    with np.load(args.motion, allow_pickle=False) as data:
        signal, mask = conditioning(Head(args.head), data["controls"], data["pose"])
    np.savez_compressed(args.output, signal=signal, mask=mask)

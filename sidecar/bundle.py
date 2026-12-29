"""Validated numerical export and immutable Avatar Bundle revisions."""
import hashlib
import io
import json
from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory

import numpy as np
import torch
from torch.nn import functional as F

PACKAGE = Path(__file__).resolve().parents[1] / "packages/avatar-bundle"
BUDGETS = {"visionOS27": 150000, "androidXR": 300000, "standalone": 400000}
PROPERTIES = ["x", "y", "z"] + [f"f_dc_{i}" for i in range(3)] + [
    f"f_rest_{i}" for i in range(9)
] + ["opacity"] + [f"scale_{i}" for i in range(3)] + [f"rot_{i}" for i in range(4)]


def digest(data):
    return hashlib.sha256(data).hexdigest()


def prune(rows, labels, limit):
    """Retain high-contribution samples per region before a global fill."""
    if rows.ndim != 2 or rows.shape[1] != 23 or labels.shape != rows.shape[:1]:
        raise ValueError("invalid cloud dimensions")
    if not torch.isfinite(rows).all() or not torch.allclose(rows[:, 19:].norm(dim=1), torch.ones_like(rows[:, 0]), atol=1e-4):
        raise ValueError("invalid Gaussian attributes")
    score = rows[:, 15].sigmoid() * rows[:, 16:19].mean(1).mul(2).exp()
    regions = labels.unique()
    if not len(rows) or len(regions) > limit:
        raise ValueError("budget cannot represent region coverage")
    keep = torch.zeros_like(labels, dtype=torch.bool)
    quota = max(1, limit // (2 * len(regions)))
    for region in regions:
        indices = (labels == region).nonzero().flatten()
        best = torch.argsort(score[indices], descending=True, stable=True)[:quota]
        keep[indices[best]] = True
    remaining = (~keep).nonzero().flatten()
    order = torch.argsort(score[remaining], descending=True, stable=True)
    keep[remaining[order[:limit - int(keep.sum())]]] = True
    return rows[keep]


def ply(rows):
    header = ["ply", "format binary_little_endian 1.0", f"element vertex {len(rows)}"]
    header.extend("property float " + prop for prop in PROPERTIES)
    return ("\n".join(header) + "\nend_header\n").encode() + rows.cpu().numpy().astype("<f4").tobytes()


def fit_pack(pack, uv, delta):
    if pack[:8] != b"GNMP\x01\0\0\0" or len(pack) < 12:
        raise ValueError("expected a GNMP v1 template")
    count = struct.unpack_from("<I", pack, 8)[0]
    if not 0 < count <= 65535 or uv.shape != (count, 2) or len(pack) <= 12 + count * 12:
        raise ValueError("GNM correspondence mismatch")
    if not torch.isfinite(uv).all() or uv.abs().max() > 1:
        raise ValueError("invalid vertex UV")
    offset = F.grid_sample(delta, uv[None, None], align_corners=True)[0, :, 0].T.cpu().numpy()
    rest = np.frombuffer(pack, "<f4", 3 * count, 12).reshape(count, 3) + offset
    if not np.isfinite(rest).all():
        raise ValueError("invalid rest surface")
    return pack[:12] + rest.astype("<f4").tobytes() + pack[12+12*count:]


def write(dest, rows, pack, sums, weights, observed, fingerprint, revision, target):
    dest = Path(dest)
    if dest.exists():
        raise FileExistsError(dest)
    dest.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=dest.parent) as tmp:
        root = Path(tmp)
        (root / "splats.ply").write_bytes(ply(rows))
        (root / "rig.gnmpack").write_bytes(pack)
        with (root / "sums.bin").open("wb") as f:
            np.savez(f, sums=sums.cpu().numpy(), weights=weights.cpu().numpy(),
                     observed=sorted(observed), target=target)
        meta = dict(source="single-image", provenance="gaussianexpo/uv1@" + fingerprint,
                    revision=revision, splatCount=len(rows), shDegree=1, decoderSha256=fingerprint)
        (root / "metadata.json").write_text(json.dumps(meta))
        subprocess.run(["node", PACKAGE / "writer.mjs", root, root / "result"], check=True)
        (root / "result").rename(dest)


def read_state(folder, fingerprint, target):
    root = Path(folder)
    manifest = json.loads((root / "manifest.json").read_text())
    refresh = manifest["refresh"]
    if (manifest["version"] != 1 or refresh.get("decoderSha256") != fingerprint
            or manifest["provenance"] != "gaussianexpo/uv1@" + fingerprint or "dynamic" in manifest):
        raise ValueError("incompatible refresh revision")
    for name, info in [("rig.gnmpack", manifest["rig"]), ("splats.ply", manifest["splats"]),
                       ("refresh/sums.bin", refresh["sums"])]:
        data = (root / name).read_bytes()
        if len(data) != info["bytes"] or digest(data) != info["sha256"]:
            raise ValueError("corrupt bundle payload")
    with np.load(io.BytesIO(data), allow_pickle=False) as saved:
        if saved["target"].item() != target:
            raise ValueError("target changed")
        sums, weights = (torch.from_numpy(saved[key]) for key in ("sums", "weights"))
        if not torch.isfinite(sums).all() or not torch.isfinite(weights).all() or (weights < 0).any():
            raise ValueError("invalid accumulated evidence")
        return sums, weights, set(saved["observed"].tolist()), refresh["version"]

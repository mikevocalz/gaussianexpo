"""Single portrait creation and incremental refresh for Avatar Bundle v1."""
import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

import numpy as np
from PIL import Image, ImageOps
import torch

from . import bundle, registry


def portrait(path, device):
    with Image.open(path) as raw:
        if raw.width * raw.height > 32000000:
            raise ValueError("portrait exceeds 32 MP")
        image = ImageOps.exif_transpose(raw).convert("RGB")
        image = ImageOps.pad(image, (512, 512), method=Image.Resampling.LANCZOS)
    rgb = np.array(image)
    pixels = torch.from_numpy(rgb).to(device).float().permute(2, 0, 1)[None] / 255
    return pixels, bundle.digest(rgb.tobytes())


@torch.inference_mode()
def reconstruct(model, assets, fingerprint, images, dest, target, prior=None):
    device = assets["rest"].device
    if prior:
        sums, weights, seen, revision = bundle.read_state(prior, fingerprint, target)
        sums, weights = sums.to(device), weights.to(device)
        if sums.shape != model.uv.query.shape or weights.shape != sums[:, :1].shape:
            raise ValueError("refresh dimensions changed")
    else:
        sums = weights = None
        seen, revision = set(), 0
    changed = False
    for path, yaw in images:
        pixels, key = portrait(path, device)
        if key in seen:
            continue
        if not -180 <= yaw <= 180:
            raise ValueError("invalid yaw")
        refresh = sums is not None
        views = [yaw] if refresh else [-135, -70, -35, 35, 70, 135, 180]
        angles = torch.tensor(views, device=device, dtype=torch.float32).deg2rad()
        sample, confidence = model.observe(pixels, angles, assets["atlas"], assets["body"], refresh=refresh)
        if not torch.isfinite(sample).all() or not torch.isfinite(confidence).all():
            raise ValueError("nonfinite observation")
        if not confidence.any():
            continue
        sums = sample if sums is None else sums + sample
        weights = confidence if weights is None else weights + confidence
        changed = True
        seen.add(key)
    if not changed:
        raise ValueError("no new visible evidence")
    rows, delta = model.decode(sums, weights, assets["rest"])
    rows = rows[0].permute(1, 2, 0).reshape(-1, 23)
    labels = assets["labels"].flatten()
    valid = labels >= 0
    rows = bundle.prune(rows[valid], labels[valid], bundle.BUDGETS[target])
    pack = bundle.fit_pack(assets["pack"], assets["vertex_uv"], delta)
    bundle.write(dest, rows, pack, sums, weights, seen, fingerprint, revision + int(bool(prior)), target)


def refresh(prior, images, dest, *, reference, sha256, target, device="cpu"):
    """images is a sequence of (same-subject still path, calibrated yaw in degrees)."""
    model, assets = registry.load(reference, sha256, device)
    reconstruct(model, assets, sha256, images, dest, target, prior)


def mock(dest):
    """Connectivity only. The Phase 1 synthetic fixture contains no captured pixels."""
    dest = Path(dest)
    dest.parent.mkdir(exist_ok=True, parents=True)
    with TemporaryDirectory(dir=dest.parent) as folder:
        tmp = Path(folder) / "fixture"
        subprocess.run(["node", bundle.PACKAGE / "fixture.mjs", tmp], check=True)
        path = tmp / "manifest.json"
        m = json.loads(path.read_text())
        m["provenance"] = "MOCK | synthetic.ply and single-triangle rig | no reconstruction"
        path.write_text(json.dumps(m, indent=2))
        if dest.exists():
            raise FileExistsError(dest)
        tmp.rename(dest)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("output", type=Path)
    p.add_argument("--image", type=Path)
    p.add_argument("--checkpoint", required=True)
    p.add_argument("--sha256")
    p.add_argument("--device", choices=["cpu", "cuda"], default="cpu")
    p.add_argument("--target", choices=bundle.BUDGETS, default="visionOS27")
    p.add_argument("--mode", choices=["local", "remote"], default="local")
    p.add_argument("--endpoint")
    p.add_argument("--refresh", type=Path)
    p.add_argument("--yaw", type=float, default=0)
    a = p.parse_args()
    if a.output.exists():
        p.error("use a new output directory")
    if a.checkpoint == "mock":
        if a.mode != "local" or a.refresh or a.image:
            p.error("mock is local and cannot consume personal captures")
        return mock(a.output)
    if not a.image or not a.sha256:
        p.error("supply --image and --sha256")
    if not a.refresh and a.yaw:
        p.error("use a frontal portrait for creation")
    if a.mode == "remote":
        if not a.endpoint or a.refresh:
            p.error("remote creation requires --endpoint. Keep refresh state on the original host")
        from .remote import create
        return create(a)
    model, assets = registry.load(a.checkpoint, a.sha256, a.device)
    reconstruct(model, assets, a.sha256, [(a.image, a.yaw)], a.output, a.target, a.refresh)


if __name__ == "__main__":
    main()

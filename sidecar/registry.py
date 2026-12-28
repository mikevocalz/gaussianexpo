"""Only explicit local files or a pinned, already cached Hub snapshot."""
from pathlib import Path
import io
import os
import re
import torch

from .bundle import digest
from .reconstruct_single import Reconstructor


def resolve(reference):
    if not reference.startswith("hf://"):
        return Path(reference)
    match = re.fullmatch(r"hf://([\w-]+)/([\w-]+)@([0-9a-f]{40})/([\w-]+\.pt)", reference)
    if not match:
        raise ValueError("expected hf://owner/model@commit/file.pt")
    owner, model, commit, name = match.groups()
    root = Path(os.getenv("HF_HOME", Path.home() / ".cache/huggingface"))
    return root / "hub" / f"models--{owner}--{model}" / "snapshots" / commit / name


def load(reference, expected, device):
    path = resolve(reference)
    if not path.is_file():
        raise FileNotFoundError("TODO(EXTERNAL) provide an approved gaussianexpo/uv1 checkpoint")
    data = path.read_bytes()
    if digest(data) != expected:
        raise ValueError("checkpoint digest mismatch")
    ckpt = torch.load(io.BytesIO(data), map_location="cpu", weights_only=True)
    if ckpt["architecture"] != "gaussianexpo/uv1":
        raise ValueError("unknown checkpoint architecture")
    width, size = ckpt["width"], ckpt["size"]
    if not (4 <= width <= 128 and width % 4 == 0 and 8 <= size <= 768):
        raise ValueError("invalid model dimensions")
    model = Reconstructor(width, size)
    model.load_state_dict(ckpt["state_dict"], strict=True)
    for key, channels in [("rest", 3), ("atlas", 3), ("body", 1), ("labels", 1)]:
        a = ckpt[key]
        if a.shape != (channels, size, size) or not torch.isfinite(a).all():
            raise ValueError("bad " + key)
        ckpt[key] = a.to(device)
    if ckpt["labels"].is_floating_point() or not (ckpt["labels"] >= 0).any():
        raise ValueError("expected integer UV labels")
    ckpt["vertex_uv"] = ckpt["vertex_uv"].to(device)
    ckpt["pack"] = ckpt["pack"].contiguous().numpy().tobytes()
    return model.to(device).eval(), ckpt

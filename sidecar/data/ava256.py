"""Read licensed local Ava256-FLAME-GNM pairs, without assuming v4 topology."""
import json
from pathlib import Path
import numpy as np

DATASET = "myned-ai/Ava256-FLAME-GNM"
REVISION = "a2c0c1dbad14af7a551a4e128962c11c32aa2ecc"


def read_pair(root, subject, frame):
    root = Path(root)
    if not subject or Path(subject).name != subject or subject in (".", ".."):
        raise ValueError("Invalid subject")
    cameras = json.loads((root / "metadata/cameras.json").read_text())[subject]
    result = {"cameras": cameras}
    for kind in ("gnm", "flame"):
        with np.load(root / kind / f"{subject}.npz", allow_pickle=False) as data:
            indices = np.flatnonzero(data["frame_ids"].astype(str) == str(frame))
            if len(indices) != 1:
                raise ValueError(f"Missing or ambiguous {kind} frame")
            vertices = np.asarray(data["vertices_world"][indices[0]], dtype=np.float64)
            if vertices.ndim != 2 or vertices.shape[1] != 3 or not vertices.size or not np.isfinite(vertices).all():
                raise ValueError(f"Invalid {kind} vertices")
            result[kind + "_vertices_mm"] = vertices
    return result

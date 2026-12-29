import json

import numpy as np
from ai_edge_litert.interpreter import Interpreter


def map_poses(folder, values):
    """Run Google's local mapper with full label-order checks on both spaces."""
    root = folder / "gnm_head_pca_to_openxr"
    meta = json.loads((root / "metadata.json").read_text())
    for key, archive in [("input", "gnm_head"), ("output", "gnm_openxr_head")]:
        with np.load(folder / (archive + ".npz"), allow_pickle=False) as f:
            if list(f["expression_names"]) != meta[key + "_expression_names"]:
                raise ValueError("Incompatible " + key + " ordering")
    model = Interpreter(model_path=str(root / "model.tflite"), num_threads=1)
    model.allocate_tensors()
    (src,) = model.get_input_details()
    (dst,) = model.get_output_details()
    x = np.asarray(values, dtype=np.float32)
    if x.shape[-1] != 383 or not np.isfinite(x).all():
        raise ValueError("Expected finite Head PCA expression coefficients")
    result = []
    for row in x.reshape(-1, 383):
        model.set_tensor(src["index"], row[None])
        model.invoke()
        result.append(model.get_tensor(dst["index"])[0])
    y = np.asarray(result).reshape(x.shape[:-1] + (68,))
    if not np.isfinite(y).all():
        raise ValueError("nonfinite OpenXR expression")
    return y

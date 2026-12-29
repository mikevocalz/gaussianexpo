#!/usr/bin/env python3
"""Generate the row-major OpenXR-to-GNM PCA projection matrix.

The conversion follows Google's Apache-2.0 GNM OpenXR conversion documentation: a
regularized least-squares projection between the masked expression bases of GNM HEAD
and OPENXR_HEAD. The inputs are public GNM v4 model files; no Doppel/APKM data is used.
"""

import argparse
import hashlib
import json
import sys
from pathlib import Path

import numpy as np

HEAD_SHA256 = "89bfb586614cf9baf7afbbe552877d6e96ea9d1877117fb8d01ebca0b0a2fc44"
OPENXR_HEAD_SHA256 = "92b12b276fa9612c529ff58ff68847691ba31ec3551f498f8f7e32a5dc544229"
PROJECTION_SHA256 = "9c8c2c8e3b1713c6eae68fbdeaffc841a9de7f4cd382dc45a747e2334768e58a"
NONZERO_THRESHOLD = 1e-4
LAMBDA = 1e-4

OPENXR_EXPRESSION_NAMES = [
    "brow_lowerer_l",
    "brow_lowerer_r",
    "cheek_puff_l",
    "cheek_puff_r",
    "cheek_raiser_l",
    "cheek_raiser_r",
    "cheek_suck_l",
    "cheek_suck_r",
    "chin_raiser_b",
    "chin_raiser_t",
    "dimpler_l",
    "dimpler_r",
    "eyes_closed_l",
    "eyes_closed_r",
    "eyes_look_down_l",
    "eyes_look_down_r",
    "eyes_look_left_l",
    "eyes_look_left_r",
    "eyes_look_right_l",
    "eyes_look_right_r",
    "eyes_look_up_l",
    "eyes_look_up_r",
    "inner_brow_raiser_l",
    "inner_brow_raiser_r",
    "jaw_drop",
    "jaw_sideways_left",
    "jaw_sideways_right",
    "jaw_thrust",
    "lid_tightener_l",
    "lid_tightener_r",
    "lip_corner_depressor_l",
    "lip_corner_depressor_r",
    "lip_corner_puller_l",
    "lip_corner_puller_r",
    "lip_funneler_lb",
    "lip_funneler_lt",
    "lip_funneler_rb",
    "lip_funneler_rt",
    "lip_pressor_l",
    "lip_pressor_r",
    "lip_pucker_l",
    "lip_pucker_r",
    "lip_stretcher_l",
    "lip_stretcher_r",
    "lip_suck_lb",
    "lip_suck_lt",
    "lip_suck_rb",
    "lip_suck_rt",
    "lip_tightener_l",
    "lip_tightener_r",
    "lips_toward",
    "lower_lip_depressor_l",
    "lower_lip_depressor_r",
    "mouth_left",
    "mouth_right",
    "nose_wrinkler_l",
    "nose_wrinkler_r",
    "outer_brow_raiser_l",
    "outer_brow_raiser_r",
    "upper_lid_raiser_l",
    "upper_lid_raiser_r",
    "upper_lip_raiser_l",
    "upper_lip_raiser_r",
    "tongue_out",
    "tongue_left",
    "tongue_right",
    "tongue_up",
    "tongue_down",
]


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as file:
        for chunk in iter(lambda: file.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def checked_model(path, expected_sha256, variant):
    actual = sha256(path)
    if actual != expected_sha256:
        raise ValueError(f"{path} has sha256 {actual}, expected {expected_sha256}")
    model = np.load(path)
    if str(model["version"]) != "4.0" or str(model["variant"]) != variant:
        raise ValueError(f"{path} is not GNM v4.0 {variant}")
    return model


def vertex_group_indices(model):
    names = [str(name) for name in model["vertex_group_names"]]
    groups = model["vertex_groups"]
    if "head" in names:
        operations = [("|", "head"), ("-", "upper_teeth_and_gums")]
    else:
        operations = [
            ("|", "skin"),
            ("|", "lower_teeth_and_gums"),
            ("|", "tongue"),
            ("-", "upper_teeth_and_gums"),
        ]
    mask = np.zeros(groups.shape[1], dtype=bool)
    for operator, name in operations:
        group = groups[names.index(name)] > NONZERO_THRESHOLD
        if operator == "|":
            mask |= group
        else:
            mask &= ~group
    return np.where(mask)[0]


def masked_expression_basis(model, indices):
    basis = model["expression_basis"][:, indices]
    components, vertices = basis.shape[:2]
    return basis.reshape(components, vertices * 3).T


def generate(head_path, openxr_head_path, output_path):
    head = checked_model(head_path, HEAD_SHA256, "head")
    openxr_head = checked_model(openxr_head_path, OPENXR_HEAD_SHA256, "openxr_head")

    openxr_names = [str(name) for name in openxr_head["expression_names"]]
    if openxr_names != OPENXR_EXPRESSION_NAMES:
        raise ValueError("OPENXR_HEAD expression names do not match the public 68-channel order")
    if not np.array_equal(head["vertex_groups"], openxr_head["vertex_groups"]):
        raise ValueError("HEAD and OPENXR_HEAD vertex groups differ")
    if head["expression_basis"].shape[1:] != openxr_head["expression_basis"].shape[1:]:
        raise ValueError("HEAD and OPENXR_HEAD vertex topology differs")

    head_indices = vertex_group_indices(head)
    openxr_indices = vertex_group_indices(openxr_head)
    if not np.array_equal(head_indices, openxr_indices):
        raise ValueError("HEAD and OPENXR_HEAD masked vertices differ")

    target = masked_expression_basis(head, head_indices)
    source = masked_expression_basis(openxr_head, openxr_indices)
    regularizer = LAMBDA * np.eye(target.shape[1])
    conversion = np.linalg.inv(target.T @ target + regularizer) @ target.T @ source
    matrix = np.ascontiguousarray(conversion.T, dtype="<f4")
    payload = matrix.tobytes()
    digest = hashlib.sha256(payload).hexdigest()
    if digest != PROJECTION_SHA256:
        raise ValueError(f"generated projection has sha256 {digest}, expected {PROJECTION_SHA256}")

    output = Path(output_path)
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_bytes(payload)
    metadata = {
        "format": "gaussianexpo-openxr-to-gnm-projection-v1",
        "layout": "row-major",
        "dtype": "little-endian-f32",
        "rows": 68,
        "columns": int(matrix.shape[1]),
        "lambda": LAMBDA,
        "sha256": digest,
        "source_models": {
            "gnm_head.npz": HEAD_SHA256,
            "gnm_openxr_head.npz": OPENXR_HEAD_SHA256,
        },
        "license_note": "Derived from public Apache-2.0 Google GNM v4 models; no Doppel/APKM data is used.",
    }
    output.with_suffix(output.suffix + ".json").write_text(json.dumps(metadata, indent=2) + "\n")
    print(f"{output}: {matrix.shape[0]}x{matrix.shape[1]} matrix, sha256 {digest}")
    print(f"{output.with_suffix(output.suffix + '.json')}: provenance metadata")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--head", required=True, help="path to gnm_head.npz")
    parser.add_argument("--openxr-head", required=True, help="path to gnm_openxr_head.npz")
    parser.add_argument("--output", required=True, help="output .f32le matrix path")
    arguments = parser.parse_args()
    try:
        generate(arguments.head, arguments.openxr_head, arguments.output)
    except (KeyError, OSError, ValueError) as error:
        print(f"generate-openxr-projection: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

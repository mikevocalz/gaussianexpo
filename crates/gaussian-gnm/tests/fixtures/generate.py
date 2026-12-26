"""Writes golden.bin with Google's own GNM Body v4 evaluator. See README.md."""

import struct
import sys

import numpy as np
from gnm.shape import gnm_numpy

VERTEX_STRIDE = 37

gnm = gnm_numpy.GNM.from_custom_file(sys.argv[1])
rng = np.random.default_rng(4)


def case(identity=0.0, expression=0.0, rotation=0.0, translation=0.0):
    values = [
        rng.standard_normal(gnm.identity_dim) * identity,
        rng.standard_normal(gnm.expression_dim) * expression,
        rng.standard_normal(gnm.num_joints * 3) * rotation,
        rng.standard_normal(3) * translation,
    ]
    # Skeletal modes are length ratios, not standard deviations.
    values[0][:61] *= 0.05
    return [value.astype(np.float32) for value in values]


cases = [
    case(),
    case(identity=1.0),
    case(expression=1.0),
    case(rotation=0.3),
    case(rotation=1.5),
    case(identity=1.0, expression=1.0, rotation=0.4, translation=0.5),
]

with open("golden.bin", "wb") as file:
    file.write(struct.pack("<II", len(cases), VERTEX_STRIDE))
    for identity, expression, rotations, translation in cases:
        vertices = gnm(
            identity=identity,
            expression=expression,
            rotations=rotations.reshape(-1, 3),
            translation=translation,
        )
        for array in (identity, expression, rotations, translation, vertices[::VERTEX_STRIDE]):
            file.write(np.asarray(array, dtype="<f4").tobytes())

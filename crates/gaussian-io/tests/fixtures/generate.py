"""Writes synthetic.ply, the source of the SPZ fixtures. See README.md."""

import struct
import random

random.seed(59)
names = ["x", "y", "z"]
names += [f"f_dc_{i}" for i in range(3)] + [f"f_rest_{i}" for i in range(45)]
names += ["opacity"] + [f"scale_{i}" for i in range(3)] + [f"rot_{i}" for i in range(4)]

rows = []
for _ in range(100):
    quaternion = [random.gauss(0, 1) for _ in range(4)]
    rows.append(
        [random.uniform(-3, 3) for _ in range(3)]
        + [random.uniform(-1.5, 1.5) for _ in range(3)]
        + [random.uniform(-0.9, 0.9) for _ in range(45)]
        + [random.uniform(-4, 4)]
        + [random.uniform(-7, -1) for _ in range(3)]
        + quaternion
    )

with open("synthetic.ply", "wb") as file:
    header = ["ply", "format binary_little_endian 1.0", f"element vertex {len(rows)}"]
    header += [f"property float {name}" for name in names] + ["end_header", ""]
    file.write("\n".join(header).encode())
    for row in rows:
        file.write(struct.pack(f"<{len(names)}f", *row))

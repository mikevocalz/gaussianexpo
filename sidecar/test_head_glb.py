import json
import struct
import tempfile
import unittest
from pathlib import Path

import numpy as np
from sidecar.head_glb import export


class Export(unittest.TestCase):
    def setUp(self):
        self.v = np.array([[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]], "f4")
        self.j = self.v.copy()
        self.model = dict(
            expression_names=np.array([f"control_{i}" for i in range(68)]),
            joint_names=np.array(["neck", "head", "left_eye", "right_eye"]),
            joint_parent_indices=np.array([-1, 0, 1, 1]),
            skinning_weights=np.eye(4, dtype="f4"),
            triangles=np.array([[0, 1, 2], [1, 2, 3]]),
            triangle_uvs=np.zeros((2, 3, 2), "f4"),
            expression_basis=np.zeros((68, 4, 3), "f4"),
        )
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.path = Path(self.temp.name) / "test.glb"

    def write(self):
        export(
            self.path,
            self.v,
            self.j,
            self.model,
            b"fixture",
            np.array([True, False]),
            np.ones_like(self.v),
            (np.arange(3), np.zeros((3, 68))),
        )

    def test_structure(self):
        self.write()
        data = self.path.read_bytes()
        magic, version, total, n = struct.unpack_from("<4sIII", data)
        self.assertEqual((magic, version, total), (b"glTF", 2, len(data)))
        doc = json.loads(data[20 : 20 + n])
        self.assertEqual(doc["skins"][0]["joints"], list(range(4)))
        self.assertEqual(
            doc["meshes"][0]["extras"]["targetNames"],
            self.model["expression_names"].tolist(),
        )
        for primitive in doc["meshes"][0]["primitives"]:
            self.assertEqual(len(primitive["targets"]), 68)
            self.assertIn("WEIGHTS_0", primitive["attributes"])
        self.assertTrue(all(v["byteOffset"] % 4 == 0 for v in doc["bufferViews"]))
        out = doc["animations"][0]["samplers"][0]["output"]
        self.assertEqual(doc["accessors"][out]["count"], 204)

    def test_reject_body_basis(self):
        self.model["expression_names"] = np.arange(383)
        with self.assertRaises(ValueError):
            self.write()
        self.assertFalse(self.path.exists())

    def test_bad_weights(self):
        self.model["skinning_weights"][1, 2] = float("nan")
        with self.assertRaises(ValueError):
            self.write()

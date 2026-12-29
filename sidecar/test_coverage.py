"""CPU occlusion and interpolation checks without captures or weights."""
import ctypes
from pathlib import Path
import unittest

import numpy as np


class Visibility(unittest.TestCase):
    def test_nearest_surface_in_both_orders(self):
        fn = ctypes.CDLL(str(Path(__file__).with_name("coverage.so").resolve())).raster
        fn.restype = None
        near = [[0, 0, 1], [4, 0, 1], [0, 4, 1]]
        far = [[0, 0, 2], [4, 0, 2], [0, 4, 2]]
        for index, faces in enumerate(([near, far], [far, near])):
            triangles = np.array(faces, dtype="f4")
            ids = np.full((5, 5), -1, dtype="i4")
            pixels = np.zeros((5, 5, 4), dtype="f4")
            fn(5, 5, 2, *(ctypes.c_void_p(a.ctypes.data) for a in (triangles, ids, pixels)))
            self.assertEqual(ids[1, 1], index)
            np.testing.assert_allclose(pixels[1, 1], [1, .5, .25, .25])
            self.assertEqual(ids[4, 4], -1)

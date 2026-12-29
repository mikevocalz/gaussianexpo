import unittest
import numpy as np
from sidecar.surface import surface_ids, local_contrast


class Surfaces(unittest.TestCase):
    def test_parts(self):
        t = np.array([[0,1,2],[2,3,1],[4,5,6]])
        np.testing.assert_array_equal(surface_ids(t, 7, [2,0,1], 4), [1,0,0,-1])
        for bad in ([-1], [3], [0.1]):
            with self.assertRaises(ValueError):
                surface_ids(t, 7, bad, 4)

    def test_no_leakage(self):
        p = np.ones((5,2))
        v = np.array([1.,2.,5.,4.,9.])
        def contrast(samples):
            return local_contrast(p, samples, np.array([0,0,1,0,-1]), np.array([1.,1.,1.,0.,1.]))
        np.testing.assert_allclose(contrast(v), [-1/3,1/3,0,0,0])
        np.testing.assert_allclose(contrast(v*2), contrast(v))
        with self.assertRaises(ValueError):
            contrast(v*np.nan)

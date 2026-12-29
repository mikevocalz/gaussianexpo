import unittest
import numpy as np
from export_persona import ear_colors, register_ears


class Calibration(unittest.TestCase):
    def test_sides_and_attachment(self):
        points = np.array([[-.09,.02,0],[.09,.02,0],[0.,.02,0]])
        colors = np.zeros_like(points)
        ear_colors(points, colors, [(s,np.full((50,50,3),c),1,45,25,18,0)
                                   for s,c in [(-1,75),(1,98)]])
        np.testing.assert_allclose(colors[:,0], [75,98,0])
        register_ears(points, np.zeros(3), .5)
        np.testing.assert_allclose(points[:,0], [-.081,.081,0])
        with self.assertRaises(ValueError):
            register_ears(points, np.zeros(3), 2.)

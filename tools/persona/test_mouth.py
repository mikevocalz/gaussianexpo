import unittest

import numpy as np

import controls
import mouth
from export_persona import _surface


class MouthTest(unittest.TestCase):
    def test_semantic_coverage_is_barycentric_and_corner_order_invariant(self):
        groups = {name: np.zeros(6, dtype=bool) for name in mouth.GROUPS}
        groups['upper_lip'][[1, 2]] = True
        groups['teeth'][[3, 4, 5]] = True
        groups['upper_teeth_and_gums'][[3, 4, 5]] = True
        corners = np.array([[0, 1, 2], [3, 4, 5]])
        bary = np.array([[.2, .3, .5], [.1, .8, .1]])
        colors = np.array([[112., 68., 55.], [10., 200., 20.]])
        normals = np.tile([0., 0., 1.], (2, 1))
        weights = mouth.group_weights(corners, bary, groups)
        self.assertAlmostEqual(weights['upper_lip'][0], .8)
        actual = mouth.shade(colors, normals, weights, sampled=[True, True])
        other = mouth.group_weights(corners[:, ::-1], bary[:, ::-1], groups)
        np.testing.assert_allclose(actual, mouth.shade(colors, normals, other, sampled=[True, True]))
        self.assertGreater(actual[0, 0], colors[0, 0])
        self.assertLess(actual[0, 1], colors[0, 1])
        self.assertGreater(actual[1].min(), 185.)

    def test_mouth_geometry_is_denser_without_larger_splats(self):
        vertices = np.array([[0., 0., 0.], [1., 0., 0.], [0., .2, 0.],
                             [0., 0., 1.], [1., 0., 1.], [0., .2, 1.]])
        triangles = np.array([[0, 1, 2], [3, 4, 5]])
        groups = {name: np.zeros(6, dtype=bool) for name in mouth.GROUPS}
        groups['tongue'][3:] = True
        density = mouth.sampling_density(triangles, groups)
        corners, bary, size = _surface(vertices, triangles, 100, density)
        np.testing.assert_array_equal(density, [1., 3.])
        oral = corners[:, 0] >= 3
        self.assertEqual(oral.sum(), 75)
        self.assertAlmostEqual(size[oral].max(), size[~oral].min() / np.sqrt(3.))
        np.testing.assert_allclose(bary.sum(axis=1), 1.)

    def test_pose_channels_cover_closure_rounding_and_tongue_tip(self):
        self.assertEqual(controls.PRESETS['speech_closed'], {})
        self.assertGreater(controls.PRESETS['speech_open']['jaw_drop'], controls.PRESETS['speech_round']['jaw_drop'])
        self.assertGreater(controls.PRESETS['speech_round']['lip_pucker'], 0.)
        self.assertGreater(controls.PRESETS['speech_l']['tongue_up'], 0.)
        self.assertNotIn('tongue_up', controls.PRESETS['speech_open'])


if __name__ == '__main__':
    unittest.main()

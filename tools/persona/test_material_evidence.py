import unittest

import numpy as np

from material_evidence import Material, fuse_material_evidence


def srgb(x):
    return np.where(x <= .0031308, 12.92 * x, 1.055 * x ** (1 / 2.4) - .055)


class MaterialEvidenceTests(unittest.TestCase):
    def setUp(self):
        self.base = np.random.default_rng(23).uniform(.10, .48, (44, 3))
        self.base[-6] = [.01, .007, .004]
        self.base[-5] = [.04, .023, .012]
        self.exposure = np.array([[1, 1, 1], [1.28, 1.12, 1.19], [.74, .81, .85]])
        self.rgb = srgb(self.base[None, :, :] * self.exposure[:, None, :])
        self.labels = np.full(self.rgb.shape[:2], Material.SKIN, dtype=int)
        self.labels[:, -6] = Material.BEARD
        self.labels[:, -5] = Material.BRAIDS
        self.labels[:, -4] = Material.GLASSES
        self.labels[1, -3] = Material.BEARD
        self.labels[2, -3] = Material.GLASSES
        self.weights = np.ones(self.labels.shape)

    def test_fuses_known_linear_exposure_and_keeps_hair_dark(self):
        # Wrong colors in glasses/hair never affect skin-derived gains.
        self.rgb[1, -4] = .85
        self.rgb[1, -5] = .84
        result = fuse_material_evidence(self.rgb, self.labels, self.weights)
        np.testing.assert_allclose(result.log_gain, -np.log(self.exposure), atol=1e-12)
        np.testing.assert_allclose(result.linear_rgb[:-4], self.base[:-4], atol=1e-12)
        self.assertEqual(result.material[-4], Material.GLASSES)
        self.assertTrue(np.isnan(result.linear_rgb[-4]).all())
        self.assertEqual(result.material[-3], Material.UNKNOWN)
        self.assertTrue(np.isnan(result.linear_rgb[-3]).all())

    def test_uses_indirect_overlap_and_excludes_outliers(self):
        self.weights[0, 18:] = 0
        self.weights[2, :18] = 0
        self.rgb[1, :2] = .80
        result = fuse_material_evidence(self.rgb, self.labels, self.weights)
        self.assertTrue(result.calibrated.all())
        np.testing.assert_allclose(result.log_gain, -np.log(self.exposure), atol=1e-12)
        np.testing.assert_allclose(result.linear_rgb[2:38], self.base[2:38], atol=1e-12)

    def test_does_not_treat_disconnected_or_clipped_observations_as_color(self):
        self.weights[2, :38] = 0
        self.rgb[1, -2] = 1
        result = fuse_material_evidence(self.rgb, self.labels, self.weights)
        self.assertFalse(result.calibrated[2])
        self.assertEqual(result.material[-2], Material.SKIN)
        self.assertTrue(np.isnan(result.linear_rgb[-2]).all())

    def test_masked_eyewear_cannot_be_baked_in(self):
        self.labels[2, -1] = Material.GLASSES
        self.rgb[2, -1] = .80
        result = fuse_material_evidence(self.rgb, self.labels, self.weights, agreement=.65)
        self.assertEqual(result.material[-1], Material.SKIN)
        np.testing.assert_allclose(result.linear_rgb[-1], self.base[-1], atol=1e-12)

    def test_withholds_shadowed_color_without_two_agreeing_samples(self):
        self.rgb[1, -2] = .9
        self.weights[2, -2] = 0
        result = fuse_material_evidence(self.rgb, self.labels, self.weights)
        self.assertEqual(result.material[-2], Material.SKIN)
        self.assertTrue(np.isnan(result.linear_rgb[-2]).all())

    def test_rejects_bad_contract(self):
        with self.assertRaises(ValueError):
            fuse_material_evidence(self.rgb, self.labels + 99, self.weights)
        with self.assertRaises(ValueError):
            fuse_material_evidence(self.rgb, self.labels, self.weights[:, :-1])
        with self.assertRaises(ValueError):
            fuse_material_evidence(self.rgb, self.labels, self.weights, anchor=-1)


if __name__ == "__main__":
    unittest.main()

"""Synthetic regressions for view selection and exclusion through both filters."""
from pathlib import Path
import tempfile
import unittest

import numpy as np
from PIL import Image

from export_persona import read_photo, resize_texture_exclusion, turn_texture_weight, visible


class TextureSamplingTests(unittest.TestCase):
    def test_turns_supply_texture_when_the_front_is_excluded(self):
        # Fully front-preferred, partially front-preferred, and side-only samples.
        # An excluded front must not suppress a valid turn at any of them.
        front = np.array([1., 1., .75, .75, 0., 1.])
        usable_front = np.array([False, True, False, True, True, False])
        usable_turn = np.array([True, True, True, True, True, False])
        weight = usable_turn * turn_texture_weight(front, usable_front)
        np.testing.assert_array_equal(weight, [1., 0., 1., .25, 1., 0.])

    def test_bicubic_glare_cannot_enter_a_valid_bilinear_sample(self):
        original = np.full((8, 3200, 3), 80, dtype=np.uint8)
        original[:, 400] = 255
        glare = np.zeros(original.shape[:2], dtype=np.uint8)
        glare[:, 400] = 255
        with tempfile.TemporaryDirectory() as tmp:
            image_path = Path(tmp) / 'photo.png'
            mask_path = Path(tmp) / 'mask.png'
            Image.fromarray(original).save(image_path)
            Image.fromarray(glare).save(mask_path)
            photo, mask = read_photo(image_path, mask_path)

        # At x=201 both legacy mask taps are clear, but bicubic still rings.
        legacy = np.asarray(Image.fromarray(glare).resize((1600, 4), Image.Resampling.BILINEAR)) > 0
        pose = np.array([[1, 0, 0, 0], [0, 1, 0, 0]])
        points = np.array([[201.25, 1.25, 1], [210.25, 1.25, 1]])
        old_valid, rgb, _ = visible(points, pose, photo, .01, exclusion=legacy)
        new_valid, _, _ = visible(points, pose, photo, .01, exclusion=mask)
        self.assertEqual(old_valid.tolist(), [True, True])
        self.assertNotEqual(rgb[0, 0], 80)
        self.assertEqual(rgb[1, 0], 80)
        self.assertEqual(new_valid.tolist(), [False, True])

    def test_native_size_stays_exact_and_aligned_lower_resolution_mask_is_supported(self):
        mask = np.zeros((8, 8), bool)
        mask[3, 3] = True
        np.testing.assert_array_equal(resize_texture_exclusion(mask, (8, 8), (8, 8)), mask)
        larger = resize_texture_exclusion(mask, (16, 16), (16, 16))
        expected = np.zeros((16, 16), bool)
        expected[6:8, 6:8] = True
        np.testing.assert_array_equal(larger, expected)


if __name__ == '__main__':
    unittest.main()

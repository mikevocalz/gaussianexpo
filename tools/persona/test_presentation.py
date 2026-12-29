import tempfile
import unittest
from pathlib import Path

import numpy as np
from PIL import Image

from export_persona import preview
from presentation import composite_preview, halo_tile


class PresentationTests(unittest.TestCase):
    def test_mobile_tile_matches_the_preview_and_has_transparent_edges(self):
        path = Path(__file__).resolve().parents[2] / "example/assets/persona-bust-halo.png"
        with Image.open(path) as exported:
            np.testing.assert_array_equal(np.asarray(exported), np.asarray(halo_tile()))
        alpha = np.asarray(halo_tile())[:, :, 3]
        self.assertGreater(alpha[16, 64], alpha[16, 35])
        self.assertLess(alpha.max(), 64)
        self.assertFalse(alpha[[0, -1], :].any())
        self.assertFalse(alpha[:, [0, -1]].any())

    def test_backdrop_never_changes_opaque_skin_or_the_input_array(self):
        rgb = np.full((101, 101, 3), [113, 63, 50], dtype=np.float32)
        original = rgb.copy()
        alpha = np.ones((101, 101, 1), dtype=np.float32)
        np.testing.assert_array_equal(composite_preview(rgb, alpha), original)
        np.testing.assert_array_equal(rgb, original)

    def test_real_preview_export_is_unchanged_at_face_and_brightens_bust_base(self):
        # A neutral head sample, without needing any capture or model data.
        points = np.array([[0., .07, 0.0], [0.01, .07, 0.0], [-0.01, .07, 0.0]])
        rgb = np.tile([113, 63, 50], (len(points), 1))
        with tempfile.TemporaryDirectory() as folder:
            off = Path(folder) / "off.png"
            on = Path(folder) / "on.png"
            preview(off, points, rgb, side=160, show_glow=False)
            preview(on, points, rgb, side=160)
            baseline = np.asarray(Image.open(off))
            current = np.asarray(Image.open(on))
            np.testing.assert_array_equal(baseline[:120], current[:120])
            self.assertGreater(int(current[141, 80, 2]), int(baseline[141, 80, 2]))
            np.testing.assert_array_equal(baseline[:, :2], current[:, :2])


if __name__ == "__main__":
    unittest.main()

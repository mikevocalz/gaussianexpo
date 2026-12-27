import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import numpy as np

from appearance import bust_fade, finish_bust, match_exposure
from export_persona import visible
from fit_capture_video import fit_capture


class AppearanceTests(unittest.TestCase):
    def test_exposure_matches_visible_overlap_and_ignores_clipping(self):
        anchor = np.tile([100., 90., 75.], (160, 1))
        dimmer = anchor * .88
        dimmer[:10] = 255
        overlap = np.ones(160, dtype=bool)
        corrected = match_exposure(anchor, dimmer, overlap)
        np.testing.assert_allclose(corrected[10:], anchor[10:])
        np.testing.assert_array_equal(match_exposure(anchor, dimmer, np.zeros(160, bool)), dimmer)
        np.testing.assert_array_equal(anchor[0], [100, 90, 75])

    def test_fade_and_tint_stay_below_the_face_and_do_not_modify_hands(self):
        heights = [1.405, 1.425, 1.445, 1.463, 1.63, 1.425]
        points = np.array([[0, y, 0] for y in heights])
        hand = np.array([False] * 5 + [True])
        fade = bust_fade(points, hand)
        np.testing.assert_array_equal(fade[[0, 3, 4, 5]], [0, 1, 1, 1])
        self.assertTrue(np.all(np.diff(fade[:5]) >= 0))
        original = np.full(points.shape, 50.)
        tinted = finish_bust(points, original, hand)
        self.assertGreater(tinted[1, 2], tinted[1, 0])
        np.testing.assert_array_equal(tinted[[0,4,5]], original[[0,4,5]])

    def test_projected_texture_uses_bilinear_sampling(self):
        image = np.array([[[0]*3, [100]*3], [[200]*3, [240]*3]], dtype='u1')
        pose = np.array([[1.,0,0,0], [0,1,0,0]])
        mask, rgb, _ = visible(np.array([[.5,.5,0]]), pose, image, .01)
        self.assertTrue(mask[0])
        np.testing.assert_allclose(rgb[0], [135]*3)
        mask, _, _ = visible(np.array([[.5,.5,0]]), pose, image, .01, np.zeros((2,2)))
        self.assertFalse(mask[0])

    def test_video_requires_distinct_frames_and_never_sends_audio(self):
        with self.assertRaises(ValueError):
            fit_capture('unused', 'unused', [0, 0, 1])
        with self.assertRaises(ValueError):
            fit_capture('unused', 'unused', [0, 1, float('nan')])
        with tempfile.TemporaryDirectory() as place:
            input_clip = Path(place) / 'video.mp4'
            input_clip.touch()
            frames = []
            def extract(command, *, check, timeout):
                self.assertIn('-an', command)
                frame = Path(command[-1])
                frames.append(frame)
                frame.touch()
            with patch('fit_capture_video.subprocess.run', side_effect=extract):
                with patch('fit_capture_video.export_persona') as fit:
                    fit_capture(input_clip, Path(place) / 'result', [10, 2, 12])
                    fit.assert_called_once_with(frames, Path(place) / 'result', texture_count=3, preview_turns=True)
            self.assertEqual(len(frames), 3)
            self.assertFalse(any(frame.exists() for frame in frames))

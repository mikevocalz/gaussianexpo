import tempfile
from pathlib import Path
from types import SimpleNamespace as NS
import unittest
import numpy as np
from sidecar.gnm_head import observe, evaluate_views, export_openxr, udim_tiles, verify_archives


class Head(unittest.TestCase):
    def test_convention(self):
        def forward(x):
            return x[..., :68]
        mapper = NS(pca_to_openxr=forward)
        self.assertEqual(export_openxr(mapper, np.zeros((4,383))).shape, (4,68))
        with self.assertRaises(ValueError):
            export_openxr(mapper, np.zeros(68))
        with self.assertRaises(ValueError):
            export_openxr(mapper, np.full(383, np.nan))

    def test_tiles(self):
        uv = np.array([[[i,0],[i+1,0],[i,1]] for i in range(7)])
        np.testing.assert_array_equal(udim_tiles(uv), np.arange(1001,1008))
        uv[0,1,0] = 2
        with self.assertRaises(ValueError):
            udim_tiles(uv)

    def test_wrong_archive(self):
        with tempfile.TemporaryDirectory() as directory:
            Path(directory, 'gnm_head.npz').write_bytes(b'invalid')
            with self.assertRaises(ValueError):
                verify_archives(directory)

    def test_capture_and_replay(self):
        frame = np.zeros((12,12,3), np.uint8)
        det = NS(predict_from_image=lambda image: [5])
        glr = NS(roi_from_box=lambda box: box+1, predict_from_image=lambda image,roi:
                 NS(image_sigmas=np.ones((1,729,1)), image_coordinates=np.zeros((1,729,2))))
        def regress(images, rois, camera_to_image):
            self.assertEqual(rois, [7])
            self.assertEqual(camera_to_image, [7])
            return NS(identity=np.zeros((1,253)), expression=np.ones((1,383)),
                      rotations=np.zeros((1,4,3)), translation=np.ones((1,3)))
        gmr = NS(roi_from_box=lambda box: box+2, predict_from_rois=regress)
        args = dict(detector=det, glr=glr, gmr=gmr, camera=NS(crop=lambda rois: rois))
        o = observe(frame, **args)
        views = evaluate_views(lambda **kw: kw, [o,o], np.ones(253))
        self.assertIs(views[0]['identity'], views[1]['identity'])
        self.assertFalse(views[0]['identity'].flags.writeable)
        self.assertEqual(o.identity.sum(),0)
        det.predict_from_image = lambda image: [1,2]
        with self.assertRaises(ValueError):
            observe(frame, **args)

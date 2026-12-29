import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

import numpy as np
from PIL import Image

import appearance
import body
from face_detail_gate import LABELS, compare_case, evaluate
from material_evidence import fuse_material_evidence
from multiview import reconstruct
from structure import refine
from test_multiview import fixture
from test_face_detail_gate import mask


class ReconstructionTests(unittest.TestCase):
    def test_camera_scale(self):
        manifest, _ = fixture()
        for view in manifest['views'].values():
            view['projection'] = -1e-16*np.array(view['projection'])
        self.assertTrue(reconstruct(manifest)['geometry_gate_pass'])

    def test_behind_camera_fails_even_with_coverage(self):
        manifest, _ = fixture()
        # Put one track behind the camera and keep perfect remaining observations.
        p = np.array([[1,0,0,0],[0,-1,0,0],[0,0,-1,.6]])
        manifest['views']['3']['projection'] = p
        for i in range(20):
            x = np.array([i*.002,.1,.7 if i == 0 else .2,1])
            obs = {}
            for key, view in manifest['views'].items():
                uv = np.array(view['projection']) @ x
                obs[key] = dict(xy=uv[:2]/uv[2])
            manifest['tracks'][str(i)] = dict(region='jaw',observations=obs)
        manifest['tracks'] = {k:v for k,v in manifest['tracks'].items() if k.isdecimal()}
        manifest['required_regions'] = ['jaw']
        self.assertFalse(reconstruct(manifest)['holdout']['3']['jaw']['pass'])

    def test_crown_keeps_measured_samples(self):
        points = np.tile([0.,1.64,-.03],(34,1))
        confidence = np.ones(34)
        visible = np.arange(34)<32
        measured = np.arange(34)==32
        rgb = np.full_like(points,35.)
        result = appearance.fill_scalp(points,np.full_like(points,165.),confidence,visible,measured,rgb)
        self.assertEqual(result[32,0],165)
        self.assertAlmostEqual(result[33,0],35)

    def test_expression_not_baked(self):
        rest = np.random.default_rng(0).normal(0,.02,(68,3))
        poses = [np.eye(3,4)[rows] for rows in ([0,1],[0,2],[1,2])]
        basis = np.full((1,68,3),.003)
        obs = [body.project(rest+.003,p) for p in poses]
        with patch.dict(body.MAP, vertices=np.arange(68)[:,None], weights=np.ones((68,1))):
            out = refine((rest,rest,basis,np.ones((3,1)),poses,[],rest),obs)
        np.testing.assert_allclose(out[0],rest,atol=1e-10)

    def test_visible_tongue_can_hide_cavity(self):
        ref = mask('tongue_out',False)
        ref[ref==LABELS['cavity']] = LABELS['tongue']
        self.assertTrue(compare_case(ref,ref,'tongue_out',False)['pass'])
        actual = ref.copy()
        actual[:9] = LABELS['glasses']
        self.assertFalse(compare_case(ref,actual,'tongue_out',False)['pass'])

    def test_static_render_fails_direction(self):
        with TemporaryDirectory() as d:
            root = Path(d)
            frames = []
            for case in ('neutral','look_left'):
                ref = mask(case,False)
                actual = mask('neutral',False)
                for name,arr in [('r',ref),('a',actual)]:
                    Image.fromarray(arr).save(root/(name+case+'.png'))
                frames.append(dict(subject='fixture',held_out=True,case=case,view='front',glasses=False,
                                   reference_mask='r'+case+'.png',render_mask='a'+case+'.png'))
            self.assertFalse(evaluate(dict(subject='fixture',frames=frames),root)['gaze_motion'])

    def test_disagreeing_pair(self):
        samples = np.full((2,64,3),.5)
        samples[1,-1] = .6
        result = fuse_material_evidence(samples,np.ones((2,64),int),np.ones((2,64)))
        self.assertTrue(np.isnan(result.linear_rgb[-1]).all())
        self.assertTrue(np.isfinite(result.linear_rgb[0]).all())

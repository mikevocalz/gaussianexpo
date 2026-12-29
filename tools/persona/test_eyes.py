"""Render a synthetic eye behind lid/rim occluders, and check the official model when available."""
import os
from pathlib import Path
import tempfile
import unittest

import numpy as np
from PIL import Image
from scipy.spatial.transform import Rotation

from export_persona import preview, visible
from eyes import frames, islands, materials


class EyeTests(unittest.TestCase):
    def test_islands_and_frame_encoding(self):
        left = np.array([[.03, 1.6, .126], [.033, 1.6, .126], [.03, 1.603, .126]])
        right = left - [.06, 0, 0]
        face = left - [0, .03, 0]
        vertices = np.vstack((left, right, face))
        tri = np.arange(9).reshape(3,3)
        groups = {'left_eye': np.arange(9) < 3,
                  'right_eye': (np.arange(9)>=3) & (np.arange(9)<6)}
        keep, layers = islands(vertices, tri, groups, list(groups), [[.03,1.6,.112],[-.03,1.6,.112]],
                               np.array([np.eye(3), np.eye(3)]))
        self.assertEqual(keep.tolist(), [False,False,True])
        for corners, center, _ in layers:
            packed = frames(vertices, corners, center)
            quat = (packed.astype(float) - 128) / 128
            outward = Rotation.from_quat(quat[:, [1,2,3,0]]).apply([0,0,1])[0]
            self.assertGreater(outward[2], .99)

    def test_glasses_exclusion_rejects_any_bilinear_tap(self):
        points = np.array([[10.25, 10.25, 1], [3, 3, 1]])
        pose = np.array([[1,0,0,0],[0,1,0,0]])
        photo = np.full((20,20,3), 120, dtype=np.uint8)
        mask = np.zeros((20,20), bool)
        mask[11,11] = True
        valid, _, _ = visible(points, pose, photo, .01, exclusion=mask)
        self.assertEqual(valid.tolist(), [False, True])

    def test_iris_gaze_and_occlusion_in_rendered_pixels(self):
        side = 640
        radius = .014
        x, y = np.meshgrid(np.arange(-radius, radius, .00018), np.arange(-radius, radius, .00018))
        globe = x*x+y*y < radius*radius
        surface = np.c_[x[globe], y[globe], np.sqrt(radius*radius - x[globe]**2 - y[globe]**2)]
        color = materials(surface, np.zeros(3), radius)
        rotate = lambda points: Rotation.from_rotvec([0,.32,0]).apply(points)
        with tempfile.TemporaryDirectory() as tmp:
            def render(label, points, pigment, blockers=None, blocker_color=(174,104,82)):
                if blockers is not None:
                    points = np.vstack((points, blockers))
                    pigment = np.vstack((pigment, np.tile(blocker_color, (len(blockers),1))))
                path = Path(tmp) / (label + '.png')
                preview(path, points, pigment, side=side, depth_tolerance=.0007)
                return np.asarray(Image.open(path))
            straight = render('straight', surface, color)
            gaze = render('gaze', rotate(surface), color)
            lids = np.c_[x[globe], y[globe], np.full(np.count_nonzero(globe), .018)]
            closed = render('closed', rotate(surface), color, lids)
            rim = lids[np.abs(lids[:,1]) < .0012]
            with_glasses = render('glasses', rotate(surface), color, rim, (55,76,108))
            cy, cx = round(.48*side), side//2
            self.assertLess(straight[cy,cx,0], 30)
            self.assertGreater(gaze[cy,cx,0], straight[cy,cx,0]+15)
            self.assertGreater(closed[cy,cx,0], 150)
            self.assertGreater(with_glasses[cy,cx,2], 90)
            self.assertGreater(with_glasses[cy,cx,2], with_glasses[cy,cx,0]+30)

    @unittest.skipUnless(os.environ.get('GNM_BODY_NPZ'), 'public model path not supplied')
    def test_public_gnm_model_eye_triangles_are_rigid_to_their_own_joints(self):
        from body import BODY_SHA
        import hashlib
        with Path(os.environ['GNM_BODY_NPZ']).open('rb') as stream:
            self.assertEqual(hashlib.file_digest(stream, 'sha256').hexdigest(), BODY_SHA)
        with np.load(os.environ['GNM_BODY_NPZ'], allow_pickle=False) as m:
            groups = dict(zip(m['vertex_group_names'], m['vertex_groups'] > .5))
            _, layers = islands(m['template_vertex_positions'], m['triangles'], groups,
                                m['joint_names'], m['template_joint_positions'],
                                m['bone_aligned_template_joint_orientations'])
            skin = m['deformation_rig/skinning_weights']
            control = m['deformation_rig/control_joint_indices']
            for name, (corners, _, _) in zip(('left_eye','right_eye'),layers):
                eye = np.flatnonzero(m['joint_names']==name)[0]
                self.assertGreater(len(corners), 1000)
                np.testing.assert_allclose(skin[control==eye][:,np.unique(corners)].sum(axis=0), 1.0)

    @unittest.skipUnless(os.environ.get('GNM_BODY_NPZ'), 'public model path not supplied')
    def test_template_eye_layers_survive_actual_export_and_turn_previews(self):
        from unittest.mock import patch
        from export_persona import build, mouth
        with np.load(os.environ['GNM_BODY_NPZ'], allow_pickle=False) as model:
            vertices = model['template_vertex_positions']
            joints = model['template_joint_positions']
            basis = model['expression_basis']
            center = np.array([0,1.55,.04])
            cameras = []
            for yaw in (0,.43,-.43):
                rotation = Rotation.from_rotvec([0,yaw,0]).as_matrix()
                frame = 620*np.stack([rotation[0], -rotation[1]])
                cameras.append(np.column_stack((frame,[256,256]-frame@center)))
            photo = np.full((512,512,3), [155,113,94], dtype=np.uint8)
            fit = (vertices,joints,basis,np.zeros((3,len(basis))),cameras,[],None)
            # Synthetic input: use the public template and zero expression vectors,
            # not any personalized photos or external head/expression model.
            with tempfile.TemporaryDirectory() as tmp, patch(
                'controls.targets', return_value=np.zeros((6,len(basis)))
            ):
                out = Path(tmp)
                mask = np.zeros(photo.shape[:2], bool)
                mask[:, 238:274] = True
                projected = []

                def trace_visibility(points, *args):
                    valid, rgb, direction = visible(points, *args)
                    # The exporter culls samples behind the eye globes in place.
                    # Retain both the projection-only mask and the final mask.
                    projected.append((points, valid.copy(), valid))
                    return valid, rgb, direction

                with patch('export_persona.visible', side_effect=trace_visibility), patch(
                    'export_persona.mouth.shade', wraps=mouth.shade
                ) as shade:
                    records = build(model, fit, [photo]*3, out, preview_turns=True,
                                    exclusion_masks={0: mask})
                x, y, z = projected[0][0].T
                preferred_front = (np.abs(x) < .062) & (y > 1.49) & (y < 1.666) & (z > .103)
                front, *turns = [valid for _, _, valid in projected]
                projected_turn = np.logical_or.reduce([raw for _, raw, _ in projected[1:]])
                visible_turn = np.logical_or.reduce(turns)
                observed_turn_only = preferred_front & (~front) & visible_turn
                behind_eyes = preferred_front & (~front) & projected_turn & (~visible_turn)
                sampled = shade.call_args.kwargs['sampled']
                self.assertGreater(observed_turn_only.sum(), 100)
                self.assertTrue(sampled[observed_turn_only].all())
                self.assertTrue(behind_eyes.any())
                self.assertFalse(sampled[behind_eyes].any())
                self.assertEqual(len(records), 639600)
                self.assertEqual((out/'persona.splat').stat().st_size, len(records)*32)
                self.assertTrue((out/'persona.gnmpack').stat().st_size > 0)
                scales = records[-9600:]['scale']
                self.assertTrue(np.all(scales[:,2] < scales[:,0]*.4))
                for name in ('preview.png', 'preview-left.png', 'preview-right.png'):
                    with Image.open(out/name) as image:
                        self.assertEqual(image.size, (640,640))

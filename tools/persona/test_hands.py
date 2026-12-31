import hashlib
import json
import os
import struct
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import numpy as np

import hands


def template(count=6000, seed=3):
    rng = np.random.default_rng(seed)
    p = np.c_[rng.uniform(-40, 40, count), rng.uniform(-180, 180, count), rng.uniform(-15, 15, count)]
    n = rng.normal(size=(count, 3))
    n /= np.linalg.norm(n, axis=1, keepdims=True)
    # A freckled, warm albedo with independent luminance and chroma variation.
    c = np.clip(np.array([.86, .58, .44]) * rng.uniform(.7, 1.25, (count, 1))
                * rng.uniform(.92, 1.08, (count, 3)), .05, None)
    w = rng.dirichlet(np.full(hands.BONES, .3), count)
    w[: count // 10] = 0
    w[count // 10: count // 5, 2:] = 0
    names = np.array(['right_elbow', 'right_hand'] + [f'right_hand_{f}_{k}' for f in
                     ('thumb', 'index', 'middle', 'ring', 'pinky') for k in range(1, 5)])
    return dict(p=p, n=n, c=c, ao=rng.uniform(0, .6, count), j=rng.normal(0, 50, (22, 3)), w=w, names=names)


def read(folder):
    data = (folder / 'hand-rig.bin').read_bytes()
    magic, (version, count, bones, radius, *shading) = data[:4], struct.unpack('<IIIffff', data[4:32])
    end = 32 + count * hands.RECORD.itemsize
    records = np.frombuffer(data[32:end], hands.RECORD)
    return magic, version, bones, radius, shading, records, data[end:], json.loads((folder / 'hand-rig.json').read_text())


def lit_mean(records, shading):
    shown = hands.lit(records['c'].astype(float), records['n'].astype(float), records['ao'], shading)
    return np.average(shown ** hands.GAMMA, axis=0, weights=records['fade']) ** (1 / hands.GAMMA)


class HandRigTest(unittest.TestCase):
    def test_writes_the_native_layout_with_provenance(self):
        t = hands.check(template())
        skin = np.array([171., 122., 98.])
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            hands.write(folder, 'female', t, skin)
            magic, version, bones, radius, shading, records, tail, meta = read(folder)
        self.assertEqual((magic, version, bones, tail), (b'HRG1', 2, 20, struct.pack('<I', 0)))
        np.testing.assert_allclose(shading, hands.TEMPLATES['female'][2], rtol=1e-6)
        visible = np.count_nonzero(hands._smooth((t['p'][:, 1] + 144) / 104) * 8 > 1e-3)
        self.assertEqual(len(records), min(hands.SPLATS, visible))
        self.assertAlmostEqual(radius, .81 * np.sqrt(visible / len(records)), places=5)
        self.assertTrue(np.all(records['fade'] > 0))
        self.assertTrue(np.all((records['arm'] >= 0) & (records['arm'] <= 1)))
        empty = records['w'] == 0
        np.testing.assert_array_equal(records['bone'] == 255, empty)
        self.assertTrue(np.all(records['bone'][~empty] < 20))
        self.assertTrue(np.all(np.diff(records['w'], axis=1) <= 0))
        self.assertTrue(empty.all(axis=1).any())
        self.assertEqual((meta['version'], meta['bodySplats'], meta['splats']), (2, 0, len(records)))
        self.assertEqual(meta['names'], [str(x) for x in t['names']])
        np.testing.assert_allclose(meta['joints'], t['j'], atol=5.1e-4)
        self.assertAlmostEqual(meta['radiusMm'], radius, places=5)
        self.assertEqual((meta['gender'], meta['template']), ('female', hands.TEMPLATES['female'][1]))
        self.assertEqual(meta['shading']['source'], 'reviewed persona renders')
        self.assertEqual(meta['skin']['rgb'], skin.tolist())

    def test_the_lit_hand_matches_the_measured_skin_and_keeps_its_texture(self):
        t = hands.check(template())
        for gender in hands.TEMPLATES:
            shading = hands.TEMPLATES[gender][2]
            results = []
            for skin in ([224., 182., 150.], [92., 58., 41.]):
                records, _ = hands.rig(t, skin, shading)
                np.testing.assert_allclose(lit_mean(records, shading) * 255, skin, rtol=1e-4)
                results.append(records['c'])
            # The measured skin alone sets the tone: no pull toward any default.
            np.testing.assert_allclose(results[1] / results[0],
                                       np.broadcast_to(np.divide([92, 58, 41], [224, 182, 150]), results[0].shape), rtol=1e-4)
        # The template's own relative variation survives, at 85% contrast.
        visible = hands._smooth((t['p'][:, 1] + 144) / 104) * 8 > 1e-3
        records, _ = hands.rig(t, [150., 110., 90.], shading)
        rel = t['c'][visible] @ hands.LUMA
        toned = records['c'] @ hands.LUMA
        self.assertGreater(np.corrcoef(toned, rel)[0, 1], .99)
        self.assertAlmostEqual(np.std(toned / toned.mean()) / np.std(rel / rel.mean()), .85, delta=.05)

    def test_face_skin_uses_observed_forehead_and_cheeks_only(self):
        rng = np.random.default_rng(1)
        colors = np.vstack([rng.normal([160, 120, 100], 6, (300, 3)), np.full((200, 3), 30.),
                            np.full((100, 3), 240.)])
        coverage = np.r_[np.full(300, .9), np.full(200, .1), np.full(100, 1.)]
        observed = np.r_[np.ones(500, bool), np.zeros(100, bool)]
        np.testing.assert_allclose(hands.face_skin(colors, coverage, observed), [160, 120, 100], atol=1.5)
        with self.assertRaises(ValueError):
            hands.face_skin(colors, coverage, np.zeros(600, bool))

    def test_templates_are_checked_and_pinned(self):
        t = template()
        broken = []
        for key, value in [('w', t['w'][:, :19]), ('c', -t['c']), ('n', t['n'] * 2), ('ao', np.full(len(t['p']), np.nan))]:
            broken.append({**t, key: value})
        for arrays in broken:
            with self.assertRaises(ValueError):
                hands.check(arrays)
        with self.assertRaises(KeyError):
            hands.check({k: v for k, v in t.items() if k != 'j'})
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'hand.npz'
            np.savez(path, **t)
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            with patch.dict(os.environ, PERSONA_HAND_MALE=str(path)):
                with self.assertRaisesRegex(ValueError, 'Unexpected male hand template'):
                    hands.load('male')
                with patch.dict(hands.TEMPLATES, male=('PERSONA_HAND_MALE', digest, (.42, .37, .82))):
                    np.testing.assert_allclose(hands.load('male')['c'], t['c'].astype('f4'))
        with self.assertRaises(KeyError):
            hands.load('other')

    @unittest.skipUnless(os.environ.get('GNM_BODY_NPZ'), 'public model path not supplied')
    def test_export_tones_hands_from_the_photographed_face(self):
        from scipy.spatial.transform import Rotation
        from export_persona import build
        skin = np.array([142, 98, 77])
        with np.load(os.environ['GNM_BODY_NPZ'], allow_pickle=False) as model:
            basis = model['expression_basis']
            center = np.array([0, 1.55, .04])
            cameras = []
            for yaw in (0, .43, -.43):
                rotation = Rotation.from_rotvec([0, yaw, 0]).as_matrix()
                frame = 620 * np.stack([rotation[0], -rotation[1]])
                cameras.append(np.column_stack((frame, [256, 256] - frame @ center)))
            photo = np.full((512, 512, 3), skin, dtype=np.uint8)
            fit = (model['template_vertex_positions'], model['template_joint_positions'], basis,
                   np.zeros((3, len(basis))), cameras, [], None)
            with tempfile.TemporaryDirectory() as tmp, patch('controls.targets', return_value=np.zeros((6, len(basis)))):
                out = Path(tmp)
                build(model, fit, [photo] * 3, out, hand_template=hands.check(template()), gender='male')
                *_, shading, records, _, meta = read(out)
        self.assertEqual(meta['gender'], 'male')
        np.testing.assert_allclose(meta['skin']['rgb'], skin, atol=1)
        np.testing.assert_allclose(lit_mean(records, shading) * 255, skin, atol=1)

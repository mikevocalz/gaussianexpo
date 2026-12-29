import unittest
import numpy as np
import appearance, structure, eyewear


class StructureTests(unittest.TestCase):
    def test_jaw_and_neck(self):
        lm = np.zeros((68,3))
        lm[57,1] = .03
        v = np.array([[0.,0,0],[0,.03,0],[0,-.07,0],[0,0,-.1]])
        fitted = structure.beard_envelope(v,lm,.015)
        np.testing.assert_array_equal(fitted[1:],v[1:])
        self.assertAlmostEqual(fitted[0,1],-.015)

    def test_projection_spikes(self):
        p = np.random.default_rng(0).normal(size=(50,3))*.0002
        color = np.full((50,3),100.)
        color[3] = 251.
        cleaned = appearance.correct_outliers(p,color,np.ones(50,bool))
        np.testing.assert_allclose(cleaned,100)
        self.assertEqual(color[3,0],251)

    def test_head_pitch(self):
        mask = np.zeros((200,100))
        mask[22:]=1
        points = np.array([[20,32],[80,32]])
        self.assertAlmostEqual(appearance.align_crown(points,mask),-10)

    def test_rims(self):
        joints=np.zeros((64,3))
        joints[6:8,0]=[.031,-.031]
        copy=joints.copy()
        xyz,rgb=eyewear.frame_points(joints,np.zeros((68,3)))
        self.assertEqual(xyz.shape,rgb.shape)
        self.assertTrue(np.isfinite(xyz).all())
        np.testing.assert_array_equal(joints,copy)

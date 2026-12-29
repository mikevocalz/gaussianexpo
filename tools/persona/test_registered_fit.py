import unittest
import numpy as np
import registered_fit as fit
from replay_fixed import pose


class RegisteredTest(unittest.TestCase):
    def test_no_blend_across_beard_and_eyewear(self):
        rgb=np.array([[[100,80,60],[50,60,70]],[[5,6,7],[90,80,70]]])
        out,valid=fit.fuse(rgb,np.array([[1,4],[2,0]]),np.array([[.2,1],[.8,1]]),np.ones((2,3)))
        np.testing.assert_array_equal(valid,[True,False])
        np.testing.assert_allclose(out[0],rgb[1,0])
        self.assertTrue(np.isnan(out[1]).all())

    def test_sparse_shape_rejected(self):
        with self.assertRaises(ValueError):
            fit.adjust_geometry(None,None,np.zeros((68,3)),dict(points={}))

    def test_rig_displacement(self):
        rest=np.zeros((1,3),'f4')
        basis=np.zeros((8,3,3),'f4')
        basis[0,0,0]=.01
        asset=(rest,None,basis,np.array([[0,1,2]]),np.array([[.5,.3,.2]]),np.array([False]))
        self.assertAlmostEqual(float(pose(asset,[1]+[0]*7,0)[0,0]),7.75,places=4)
        self.assertEqual(rest[0,0],0)

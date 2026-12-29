import io
import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import numpy as np
from PIL import Image

from sidecar.drive_uv import conditioning
from sidecar.head_glb import export
from sidecar.studio import Head, OPENXR, build, strands


def fixture(path):
    v = np.array([[0,.2,0],[.01,.2,0],[0,.21,0],[.01,.21,0]],"f4")
    m = dict(expression_names=np.array(OPENXR),
             joint_names=np.array(["neck","head","left_eye","right_eye"]),
             joint_parent_indices=np.array([-1,0,1,1]), skinning_weights=np.eye(4,dtype="f4"),
             triangles=np.array([[0,1,2],[1,3,2]]),
             triangle_uvs=np.array([[[0,0],[1,0],[0,1]],[[1,0],[1,1],[0,1]]],"f4"),
             expression_basis=np.zeros((68,4,3),"f4"))
    m["expression_basis"][24,:,1]=-.003
    buf = io.BytesIO()
    Image.new("RGB",(8,8),"brown").save(buf,format="PNG")
    export(path,v,v,m,buf.getvalue(),np.array([True,False]),np.ones_like(v))


class Studio(unittest.TestCase):
    def setUp(self):
        temp=TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root=Path(temp.name)
        self.src=self.root/"head.glb"
        fixture(self.src)

    def test_roundtrip(self):
        build(self.src,self.root/"out",1024)
        bundle=self.root/"out/bundle"
        m=json.loads((bundle/"manifest.json").read_text())
        for key,path in [("splats","splats.ply"),("rig","rig.gnmpack")]:
            data=(bundle/path).read_bytes()
            self.assertEqual(m[key],dict(bytes=len(data),sha256=hashlib.sha256(data).hexdigest()))
        ply=(bundle/"splats.ply").read_bytes().split(b"end_header\n")[1]
        raw=(self.root/"out/head.splat").read_bytes()
        np.testing.assert_array_equal(np.frombuffer(ply,"<f4").reshape(1024,23)[:,:3],
                                      np.frombuffer(raw,"<f4").reshape(1024,8)[:,:3])
        with self.assertRaises(ValueError):
            build(self.src,self.root/"out",1024)

    def test_uv(self):
        h=Head(self.src)
        zero,mask=conditioning(h,np.zeros(68),np.zeros(12),32)
        self.assertTrue(mask.any())
        self.assertFalse(zero.any())
        signal,_=conditioning(h,np.eye(68)[24],np.arange(12),32)
        np.testing.assert_allclose(signal[mask,1],-.003,atol=1e-7)
        self.assertFalse(signal[~mask,:3].any())
        self.assertTrue((signal[:,:,14]==11).all())
        with self.assertRaises(ValueError):
            conditioning(h,np.zeros(383),np.zeros(12))

    def test_order(self):
        self.src.write_bytes(self.src.read_bytes().replace(b"jaw_drop",b"jaw_fake"))
        with self.assertRaises(ValueError):
            Head(self.src)

    def test_registered_strands(self):
        h=Head(self.src)
        path=self.root/"groom.npz"
        points=np.array([[0,200,0],[0,202,0],[10,200,0],[10,202,0]])
        for off in (0,100):
            np.savez(path,points=points+off,offsets=[0,2,4],radii=[.1]*4)
            args=(path,h.v,64,np.random.default_rng(0),[.1,.1,.1])
            if off:
                with self.assertRaises(ValueError):
                    strands(*args)
            else:
                p=strands(*args)
                self.assertTrue(np.all(np.isclose(p[:,0],0)|np.isclose(p[:,0],.01)))


if __name__=="__main__":
    import sys
    target=Path(sys.argv[1])
    with TemporaryDirectory() as tmp:
        src=Path(tmp)/"test.glb"
        fixture(src)
        build(src,target,1024)

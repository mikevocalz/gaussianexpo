import http.client
import tempfile
import threading
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

import numpy as np
from PIL import Image
import guided_checks as checks
from guided_server import Handler, HTTPServer, Job, PROMPTS, speech


class Checks(unittest.TestCase):
    def test_quality(self):
        for color in (0, 128, 255):
            self.assertTrue(checks.quality(Image.new("L", (512, 512), color)))
        self.assertIsNone(checks.quality(Image.effect_noise((512, 512), 60)))

    def test_cues(self):
        self.assertEqual(len(PROMPTS), 20)
        for i in range(len(PROMPTS)):
            wav = speech(i)
            self.assertEqual(wav[:4], b'RIFF')
            self.assertTrue(1000 < len(wav) < 5*48000)

    def test_consistency(self):
        clean = dict(eyes=22,mouth=16,tone=np.array([150,110,80]))
        issues = checks.consistency(dict(front=clean,left45=dict(clean,eyes=3),right45=dict(clean,tone=clean["tone"]+80)))
        self.assertEqual(set(issues), {"left45","right45"})

    def test_motion(self):
        row = checks.controls(dict(jawOpen=.6, mouthLowerDownLeft=.7, eyeBlinkRight=.8))
        np.testing.assert_allclose(row[[24,51,13]], [.6,.7,.8])
        self.assertEqual(len(row),68)
        track = np.zeros((600,68))
        self.assertTrue(checks.gestures(track))
        track[:] = .9
        self.assertEqual(checks.gestures(track), [])
        track[350:400] = 0
        self.assertEqual(checks.gestures(track), ["smile"])

    def test_isolated_retake(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for i,name in enumerate(checks.PHOTOS):
                Image.effect_noise((1080,1080),60).save(root/name,format="JPEG")
            (root/'back').write_bytes((root/'front').read_bytes())
            angles = iter([0,.2,-.2,.6,-.6,0])
            with patch.object(checks,"check_clip",return_value=np.zeros((600,68))):
                failed=checks.audit(root,lambda im:(next(angles),{},dict(eyes=20,mouth=20,tone=np.array([110]*3))))
            self.assertEqual(set(failed),{"back","smile"})


class Receiver(unittest.TestCase):
    def test_consent_and_cleanup(self):
        with tempfile.TemporaryDirectory() as tmp, HTTPServer(("127.0.0.1",0),Handler) as api:
            root=Path(tmp)/"capture"
            root.mkdir()
            target=Path(tmp)/"saved"
            api.auth=b"Bearer private"
            api.job=Job(root,SimpleNamespace(output=target))
            server=threading.Thread(target=api.serve_forever,daemon=True)
            server.start()
            def call(verb,path,code,auth="Bearer private"):
                c=http.client.HTTPConnection(*api.server_address,timeout=4)
                c.request(verb,path,b"fixture",{"Authorization":auth})
                r=c.getresponse()
                r.read()
                self.assertEqual(r.status,code)
                c.close()
            try:
                call("GET","/status",401,"")
                call("PUT","/media/../test",409)
                call("POST","/build",400)
                call("POST","/approve",409)
                call("GET","/splats.ply",409)
                call("PUT","/media/front",200)
                self.assertFalse(target.exists())
                call("DELETE","/session",200)
                self.assertFalse(list(root.iterdir()))
                (root/"result").mkdir()
                (root/"motion.f32").write_bytes(b"fixture")
                (root/"front").write_bytes(b"private")
                api.job.state={"stage":"review"}
                call("POST","/approve",200)
                self.assertEqual((target/"motion.f32").read_bytes(),b"fixture")
                self.assertFalse((target/"front").exists())
                self.assertFalse(list(root.iterdir()))
            finally:
                api.shutdown()
                server.join()


if __name__=="__main__":
    unittest.main()

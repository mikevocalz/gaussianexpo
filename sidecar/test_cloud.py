"""Exercise the compiled host with synthetic bytes, no photos or checkpoints."""
import http.client
import os
from pathlib import Path
from types import SimpleNamespace
import tempfile
import threading
import unittest
from unittest.mock import patch

import guided_server as studio

WORKER = Path(__file__).resolve().parents[1]/"cloud/reconstruction/target/debug/gaussian-reconstruction"

# Test subprocess implements the CLI contract only. No model code or real media.
FIXTURE = """
import sys, os, hashlib, json
from pathlib import Path
assert 'STUDIO_TOKEN' not in os.environ and 'AVATAR_READ_TOKEN' not in os.environ
assert [Path(x).name for x in sys.argv[-3:]] == ['front','left45','right45']
output = Path(sys.argv[sys.argv.index('--out')+1])/'bundle'
output.mkdir(parents=True)
def asset(name):
    data = name.encode()
    (output/name).write_bytes(data)
    return dict(bytes=len(data),sha256=hashlib.sha256(data).hexdigest())
manifest = dict(version=1,format='ply',splatCount=150000,
                rig=asset('rig.gnmpack'),splats=asset('splats.ply'))
(output/'manifest.json').write_text(json.dumps(manifest))
"""


@unittest.skipUnless(WORKER.exists(), "build the cloud worker first")
class Cloud(unittest.TestCase):
    def setUp(self):
        workspace = tempfile.TemporaryDirectory()
        self.addCleanup(workspace.cleanup)
        self.base = Path(workspace.name)
        self.root = self.base/"session"
        self.root.mkdir()
        for name in ("front", "left45", "right45", "video", "motion.f32"):
            (self.root/name).write_bytes(b"private")
        opts = SimpleNamespace(worker=WORKER, task=None, models=self.base, output=self.base/"approved")
        self.job = studio.Job(self.root, opts)

    def run_job(self, source):
        (self.base/"reconstruct_head.py").write_text(source)
        with patch.object(studio, "__file__", str(self.base/"guided_server.py")), \
                patch.object(studio, "inspect_capture", return_value={}), \
                patch.dict(os.environ, STUDIO_TOKEN="secret", AVATAR_READ_TOKEN="read"):
            self.job.run()

    def test_retry(self):
        for code in ("raise SystemExit(1)", FIXTURE+"(output/'splats.ply').write_bytes(b'wrong')"):
            self.run_job(code)
            self.assertEqual(self.job.state["stage"], "failed")
            self.assertFalse((self.root/"result").exists())
        self.run_job(FIXTURE)
        self.assertEqual(self.job.state["stage"], "review")

    def test_approved_delivery(self):
        self.run_job(FIXTURE)
        with studio.HTTPServer(("127.0.0.1",0), studio.Handler) as server:
            server.auth = b"Bearer phone"
            server.reader = b"Bearer headset"
            server.job = self.job
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            def request(path, status, method="GET", token="headset"):
                c = http.client.HTTPConnection(*server.server_address, timeout=4)
                c.request(method, path, headers={"Authorization": "Bearer "+token})
                r = c.getresponse()
                data = r.read()
                c.close()
                self.assertEqual(r.status, status)
                return data
            try:
                request("/manifest.json", 404)
                request("/approve", 404, "POST")
                request("/approve", 200, "POST", "phone")
                self.assertFalse(list(self.root.iterdir()))
                request("/manifest.json", 401, token="other")
                request("/manifest.json", 200)
                for name in ("splats.ply", "rig.gnmpack"):
                    self.assertEqual(request("/"+name, 200), name.encode())
                for path in ("/status","/media/front","/motion.f32","/../motion.f32"):
                    request(path, 404)
                request("/session", 404, "DELETE")
                request("/session", 409, "DELETE", "phone")
                server.auth = None
                request("/manifest.json", 200)
                request("/status", 401, token="phone")
            finally:
                server.shutdown()
                thread.join()

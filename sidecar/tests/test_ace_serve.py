import json
import math
import struct
import threading
import unittest
from http.client import HTTPConnection
from http.server import ThreadingHTTPServer

from sidecar.ace.serve import BadRequest, decode, handler, performance

NAMES = ["jawOpen", "mouthClose", "mouthSmileLeft", "mouthSmileRight"]


def tone(seconds, rate):
    return b"".join(struct.pack("<h", int(8000 * math.sin(i / 9)))
                    for i in range(int(seconds * rate)))


class Performance(unittest.TestCase):
    def test_even_frames_within_range(self):
        out = performance(NAMES, [(0., [0, 0, 0, 0]), (.5, [1, 2, -1, .5])], 1.)
        self.assertEqual((out["fps"], len(out["frames"])), (30, 30))
        self.assertAlmostEqual(out["frames"][6][0], .4, places=3)
        self.assertEqual(out["frames"][29], [1, 1, 0, .5])

    def test_raw_pcm_is_resampled(self):
        self.assertAlmostEqual(len(decode(tone(1, 24000), "audio/L16; rate=24000")) / 32000,
                               1, places=1)
        self.assertEqual(decode(b"ab", "audio/L16; rate=16000"), b"ab")
        for body, kind in ((b"abc", "audio/L16; rate=16000"), (b"ab", "audio/L16; rate=99"),
                           (b"not audio", "audio/mpeg")):
            with self.assertRaises(BadRequest):
                decode(body, kind)


class Host(unittest.TestCase):
    def setUp(self):
        self.calls = []
        self.fail = False

        def run(pcm, feeling, strength):
            self.calls.append((len(pcm), feeling, strength))
            if self.fail:
                raise RuntimeError("secret detail")
            return NAMES, [(0., [0, 0, 0, 0]), (1., [1, 0, 0, 0])], "joy"
        self.server = ThreadingHTTPServer(("127.0.0.1", 0), handler(run, lambda: True, "k", 1))
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def tearDown(self):
        self.server.shutdown()
        self.server.server_close()

    def call(self, method, path, body=None, **headers):
        c = HTTPConnection(*self.server.server_address)
        headers = {k.replace("_", "-"): v for k, v in headers.items()}
        c.request(method, path, body, {"authorization": "Bearer k", **headers})
        r = c.getresponse()
        return r.status, json.loads(r.read())

    def test_contract(self):
        status, out = self.call("POST", "/v1/face", tone(1, 24000),
                                content_type="audio/L16; rate=24000", x_a2f_emotion="warmth",
                                x_a2f_emotion_intensity="low")
        self.assertEqual(status, 200)
        self.assertEqual((out["fps"], out["names"], out["emotion"]), (30, NAMES, "joy"))
        self.assertTrue(all(len(f) == len(NAMES) for f in out["frames"]))
        self.assertEqual(self.calls[0][1:], ("joy", .35))

    def test_voice_decides_without_a_named_feeling(self):
        self.call("POST", "/v1/face", tone(1, 16000), content_type="audio/L16; rate=16000")
        self.assertIsNone(self.calls[0][1])

    def test_refusals(self):
        self.assertEqual(self.call("GET", "/v1/health")[0], 200)
        self.assertEqual(self.call("GET", "/v1/health", authorization="Bearer no")[0], 401)
        self.assertEqual(self.call("POST", "/v1/face", b"")[0], 413)
        self.assertEqual(self.call("POST", "/v1/face", b"", content_length="\u00b2")[0], 413)
        self.assertEqual(self.call("POST", "/v1/face", b"xy", content_type="audio/mpeg")[0], 400)
        self.fail = True
        status, out = self.call("POST", "/v1/face", tone(1, 16000),
                                content_type="audio/L16; rate=16000")
        self.assertEqual((status, out), (502, {"error": "no face"}))


if __name__ == "__main__":
    unittest.main()

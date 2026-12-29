from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from sidecar.calibrated import run


class Calibration(unittest.TestCase):
    def test_capture_paths(self):
        with TemporaryDirectory() as tmp:
            video = Path(tmp) / "clip with spaces.mov"
            video.touch()
            calls = []
            run(["capture", tmp+"/job", str(video)], lambda *a: calls.append(a))
            self.assertEqual(calls[0][2], video.resolve())
            self.assertEqual(calls[1][1], "validate")

    def test_failed_alignment_blocks_groom(self):
        with TemporaryDirectory() as tmp:
            obj = Path(tmp) / "scan.obj"
            obj.touch()
            calls = []
            def fail(*args):
                calls.append(args)
                if "strict-qa" in args:
                    raise RuntimeError("rejected")
            with self.assertRaisesRegex(RuntimeError, "rejected"):
                run(["groom", tmp, str(obj), tmp+"/job", "--device", "cpu"], fail)
            self.assertEqual(len(calls), 2)

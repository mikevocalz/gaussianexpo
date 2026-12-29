import copy
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import numpy as np

from multiview import reconstruct


def fixture():
    angles = [-40, 0, 42, -65, 67]
    views = {}
    for i, angle in enumerate(angles):
        a = np.deg2rad(angle)
        p = np.array([[400*np.cos(a), 0, 400*np.sin(a), 300],
                      [0, -400, 0, 300], [0, 0, 0, 1.]])
        views[str(i)] = {"role": "fit" if i < 3 else "holdout", "projection": p.tolist()}
    tracks = {}
    truth = {}
    for r, region in enumerate(["jaw", "skin", "hairline", "beard", "braids"]):
        for j in range(5):
            key = f"{region}-{j}"
            xyz = np.array([.035*j-.08, .04*r-.08, .015+j*.013+r*.012])
            truth[key] = xyz
            obs = {}
            for view, camera in views.items():
                p = np.array(camera["projection"])
                pixel = p @ np.r_[xyz, 1.]
                obs[view] = {"xy": (pixel[:2]/pixel[2]).tolist()}
            tracks[key] = {"region": region, "observations": obs}
    return {"views": views, "tracks": tracks}, truth


class MultiViewTest(unittest.TestCase):
    def test_reconstructs_depth_and_rejects_fit_outlier(self):
        m, expected = fixture()
        m["tracks"]["jaw-0"]["observations"]["1"]["xy"][0] += 110
        m["tracks"]["jaw-0"]["observations"]["1"]["confidence"] = .3
        result = reconstruct(m)
        self.assertTrue(result["geometry_gate_pass"])
        for key, xyz in expected.items():
            np.testing.assert_allclose(result["points"][key]["xyz"], xyz, atol=1e-10)
        self.assertEqual(result["points"]["jaw-0"]["fit_inliers"], 2)

    def test_holdout_never_moves_forehead_or_jaw(self):
        m, _ = fixture()
        good = reconstruct(m)
        altered = copy.deepcopy(m)
        altered["tracks"]["jaw-0"]["observations"]["3"]["xy"][0] += 30
        result = reconstruct(altered)
        self.assertEqual(result["points"], good["points"])
        self.assertFalse(result["geometry_gate_pass"])
        self.assertFalse(result["holdout"]["3"]["jaw"]["pass"])

    def test_degenerate_views_and_missing_regions_fail(self):
        m, _ = fixture()
        m["views"]["1"]["projection"] = m["views"]["0"]["projection"]
        m["views"]["2"]["projection"] = m["views"]["0"]["projection"]
        self.assertEqual(reconstruct(m)["points"], {})
        m, _ = fixture()
        m["required_regions"] = ["jaw", "glasses"]
        self.assertFalse(reconstruct(m)["geometry_gate_pass"])

    def test_cli_passes_and_fails_closed(self):
        m, _ = fixture()
        with tempfile.TemporaryDirectory() as root:
            source, out = (Path(root)/x for x in ("source.json", "result.json"))
            cli = [sys.executable, str(Path(__file__).with_name("multiview.py")), str(source), str(out)]
            source.write_text(json.dumps(m))
            self.assertEqual(subprocess.run(cli, capture_output=True).returncode, 0)
            data = out.read_bytes()
            self.assertEqual(subprocess.run(cli, capture_output=True).returncode, 2)
            self.assertEqual(out.read_bytes(), data)
            out.unlink()
            m["required_regions"] = ["glasses"]
            source.write_text(json.dumps(m))
            self.assertEqual(subprocess.run(cli, capture_output=True).returncode, 1)
            self.assertFalse(json.loads(out.read_text())["geometry_gate_pass"])


if __name__ == "__main__":
    unittest.main()

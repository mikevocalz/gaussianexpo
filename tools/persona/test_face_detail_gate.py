import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

import numpy as np
from PIL import Image

from face_detail_gate import EYE_CASES, LABELS, compare_case, evaluate, required_cases


def mask(case, glasses):
    result = np.zeros((96, 96), dtype=np.uint8)

    def paint(name, y, x, h=4, w=4):
        result[y:y+h, x:x+w] = LABELS[name]

    if case in EYE_CASES:
        shift_x = {"look_left": -3, "look_right": 3}.get(case, 0)
        shift_y = {"look_up": -3, "look_down": 3}.get(case, 0)
        for side, x in (("left", 22), ("right", 62)):
            paint(f"{side}_lid", 16, x, 4, 16)
            if case not in (f"blink_{side}", "blink_both"):
                paint(f"{side}_sclera", 22, x, 14, 16)
                paint(f"{side}_iris", 27 + shift_y, x + 6 + shift_x)
        if glasses:
            paint("glasses", 37, 18, 4, 62)
    else:
        paint("upper_lip", 53, 30, 4, 36)
        y = 57 if case.endswith("_closed") else 73
        paint("lower_lip", y, 30, 4, 36)
        if not case.endswith("_closed"):
            paint("cavity", 57, 34, 16, 28)
            if case in ("smile", "wide_vowel", "tongue_l"):
                paint("upper_teeth", 57, 37, 4, 22)
            if case == "wide_vowel":
                paint("lower_teeth", 69, 37, 4, 22)
            if case == "tongue_l":
                paint("tongue", 62, 44, 8, 8)
            if case == "tongue_out":
                paint("tongue", 65, 44, 15, 8)
    return result


class FaceDetailGateTest(unittest.TestCase):
    def test_all_evidence_exercises_cli_and_missing_case_fails(self):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            cases = []
            for i, (view, case, glasses) in enumerate(sorted(required_cases())):
                a = mask(case, glasses)
                ref, render = f"{i}-reference.png", f"{i}-render.png"
                for p in (ref, render):
                    Image.fromarray(a).save(root / p)
                cases.append({"view": view, "case": case, "glasses": glasses, "subject": "fixture",
                              "held_out": True, "reference_mask": ref, "render_mask": render})
            data = {"subject": "fixture", "frames": cases}
            self.assertTrue(evaluate(data, root)["pass"])
            self.assertEqual(len(cases), 60)
            path, report = root / "capture.json", root / "report.json"
            cli = [sys.executable, str(Path(__file__).with_name("face_detail_gate.py")),
                   str(path), str(report)]
            path.write_text(json.dumps(data))
            self.assertEqual(subprocess.run(cli, capture_output=True).returncode, 0)
            report.unlink()
            missing = cases.pop()
            self.assertFalse(evaluate(data, root)["pass"])
            path.write_text(json.dumps(data))
            self.assertEqual(subprocess.run(cli, capture_output=True).returncode, 1)
            self.assertTrue(json.loads(report.read_text())["missing"])
            cases.append(missing)
            cases[1]["render_mask"] = cases[0]["reference_mask"]
            with self.assertRaisesRegex(ValueError, "aliased or reused"):
                evaluate(data, root)

    def test_blink_cannot_leak_iris_even_behind_glasses(self):
        a = mask("blink_both", True)
        render = a.copy()
        render[22, 23] = LABELS["left_iris"]
        result = compare_case(a, render, "blink_both", True)
        self.assertFalse(result["pass"])
        self.assertEqual(result["features"]["left_iris"]["failure"], "unexpected_visible_pixels")

    def test_lip_seal_cannot_leak_teeth_cavity_or_tongue(self):
        for case in ("m_closed", "b_closed", "p_closed"):
            a = mask(case, False)
            for part in ("upper_teeth", "lower_teeth", "tongue", "cavity"):
                render = a.copy()
                render[56, 41] = LABELS[part]
                result = compare_case(a, render, case, False)
                self.assertEqual(result["features"][part]["failure"], "unexpected_visible_pixels")

    def test_wrong_gaze_and_missing_tongue_fail_individually(self):
        result = compare_case(mask("look_left", False), mask("look_right", False), "look_left", False)
        self.assertEqual(result["features"]["left_iris"]["failure"], "shape_mismatch")
        a = mask("tongue_l", False)
        render = a.copy()
        render[render == LABELS["tongue"]] = LABELS["cavity"]
        result = compare_case(a, render, "tongue_l", False)
        self.assertFalse(result["pass"])
        self.assertEqual(result["features"]["tongue"]["failure"], "shape_mismatch")
        self.assertEqual(compare_case(render, render, "tongue_l", False)["features"]["tongue"]["failure"],
                         "invalid_reference_visibility")


if __name__ == "__main__":
    unittest.main()

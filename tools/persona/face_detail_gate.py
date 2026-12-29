"""Local close-up acceptance gate for aligned reference and rendered ID masks."""
import argparse
import json
from pathlib import Path
import sys

import numpy as np
from PIL import Image


LABELS = {
    "left_iris": 1, "right_iris": 2, "left_sclera": 3, "right_sclera": 4,
    "left_lid": 5, "right_lid": 6, "upper_lip": 7, "lower_lip": 8,
    "upper_teeth": 9, "lower_teeth": 10, "tongue": 11, "cavity": 12,
    "glasses": 13,
}
EYES = ("left_iris", "right_iris", "left_sclera", "right_sclera", "left_lid", "right_lid")
MOUTH = ("upper_lip", "lower_lip", "upper_teeth", "lower_teeth", "tongue", "cavity")
ORAL = set(MOUTH[2:])
VIEWS = ("front", "left_3q", "right_3q")
EYE_CASES = ("neutral", "look_left", "look_right", "look_up", "look_down",
             "blink_left", "blink_right", "blink_both")
MOUTH_CASES = ("smile", "m_closed", "b_closed", "p_closed", "rounded_vowel", "wide_vowel", "tongue_l", "tongue_out")
CLOSED = {"m_closed", "b_closed", "p_closed"}
GLASSES_CASES = ("neutral", "look_left", "look_right", "blink_both")
MIN_REFERENCE_PIXELS = 8
MIN_FEATURE_IOU = .60
MAX_ABSENT_PIXELS = 0


def required_cases():
    result = {(view, case, False) for view in VIEWS for case in (*EYE_CASES, *MOUTH_CASES)}
    return result | {(view, case, True) for view in VIEWS for case in GLASSES_CASES}


def _required_visibility(case, glasses):
    if case in EYE_CASES:
        show = set(EYES[4:])
        hide = set()
        for side in ("left", "right"):
            features = {f"{side}_iris", f"{side}_sclera"}
            if case in (f"blink_{side}", "blink_both"):
                hide.update(features)
            else:
                show.update(features)
        if glasses:
            show.add("glasses")
        else:
            hide.add("glasses")
        return show, hide
    show = set(MOUTH[:2])
    if case in CLOSED:
        return show, set(ORAL) | {"glasses"}
    if case != "tongue_out":
        show.add("cavity")
    if case == "smile":
        show.add("upper_teeth")
    if case == "wide_vowel":
        show.update(("upper_teeth", "lower_teeth"))
    if case in ("tongue_l", "tongue_out"):
        show.add("tongue")
    return show, {"glasses"}


def _load_mask(root, relative):
    path = (root / relative).resolve(strict=True)
    if not path.is_relative_to(root):
        raise ValueError("Mask path must stay inside the manifest directory")
    with Image.open(path) as im:
        if im.format != "PNG" or im.mode != "L":
            raise ValueError("Semantic masks must be lossless grayscale ID PNGs")
        if not all(96 <= side <= 2048 for side in im.size):
            raise ValueError("Masks must be 96–2048 pixels per side")
        a = np.array(im)
    if a.max() > max(LABELS.values()):
        raise ValueError("Semantic mask contains an unknown ID")
    return a


def compare_case(ref, actual, case, glasses):
    if ref.shape != actual.shape:
        raise ValueError("Reference/render grids must be identical")
    show, hide = _required_visibility(case, glasses)
    features = (*EYES, "glasses") if case in EYE_CASES else (*MOUTH, "glasses")
    metrics = {}
    for name in features:
        r = ref == LABELS[name]
        a = actual == LABELS[name]
        nref, nactual = int(r.sum()), int(a.sum())
        union = int((r | a).sum())
        iou = float((r & a).sum()) / union if union else None
        reason = None
        if ((name in show and nref < MIN_REFERENCE_PIXELS)
                or (name in hide and nref != 0)):
            reason = "invalid_reference_visibility"
        elif nref == 0 and nactual > MAX_ABSENT_PIXELS:
            reason = "unexpected_visible_pixels"
        elif nref and (iou is None or iou < MIN_FEATURE_IOU):
            reason = "shape_mismatch"
        metrics[name] = {"reference_pixels": nref, "render_pixels": nactual,
                         "iou": iou, "failure": reason}
    return {"pass": all(v["failure"] is None for v in metrics.values()), "features": metrics}


def _validate_distinct_references(references):
    # Identical references across two expressions would let a static render
    # trivially pass. Require visible iris motion in the front view.
    for glasses, motions in ((False, EYE_CASES[1:5]), (True, GLASSES_CASES[1:3])):
        key = ("front", "neutral", glasses)
        if key not in references:
            continue
        neutral = references[key]
        for case in motions:
            key = ("front", case, glasses)
            if key not in references:
                continue
            moved = references[key]
            if neutral.shape != moved.shape:
                raise ValueError("Front gaze references must share an aligned crop")
            axis = int(case in ("look_left", "look_right"))
            for name in ("left_iris", "right_iris"):
                yx0 = np.argwhere(neutral == LABELS[name])
                yx1 = np.argwhere(moved == LABELS[name])
                if min(len(yx0), len(yx1)) < MIN_REFERENCE_PIXELS:
                    raise ValueError(f"Insufficient iris reference for {case}")
                # Cases use image coordinates (viewer's left/right/up/down).
                sign = -1 if case in ("look_left", "look_up") else 1
                if sign * (yx1[:, axis].mean() - yx0[:, axis].mean()) < 2:
                    raise ValueError(f"Reference gaze does not move in the declared direction: {case}")


def evaluate(manifest, root):
    root = Path(root).resolve()
    frames = manifest["frames"]
    if not isinstance(manifest["subject"], str) or not manifest["subject"].strip():
        raise ValueError("Use an opaque, nonempty subject key")
    if not isinstance(frames, list) or len(frames) > len(required_cases()):
        raise ValueError("Invalid number of frames")
    results, references, seen, seen_paths = {}, {}, set(), set()
    renders = {}
    expected = required_cases()
    for row in frames:
        if type(row["glasses"]) is not bool:
            raise ValueError("glasses must be a boolean")
        key = (row["view"], row["case"], row["glasses"])
        if key not in expected or key in seen:
            raise ValueError("Unknown or duplicate close-up case")
        if row["subject"] != manifest["subject"] or row["held_out"] is not True:
            raise ValueError("Every reference must be an unused frame from this capture")
        paths = [(root / row[k]).resolve(strict=True) for k in ("reference_mask", "render_mask")]
        if paths[0] == paths[1] or any(path in seen_paths for path in paths):
            raise ValueError("Masks must not be aliased or reused between cases")
        seen_paths.update(paths)
        seen.add(key)
        ref, render = (_load_mask(root, row[k]) for k in ("reference_mask", "render_mask"))
        if key[0] == "front" and key[1] in EYE_CASES:
            references[key] = ref
            renders[key] = render
        label = f"{key[0]}/{key[1]}/{'glasses' if key[2] else 'bare'}"
        results[label] = compare_case(ref, render, key[1], key[2])
        if any(m["failure"] == "invalid_reference_visibility" for m in results[label]["features"].values()):
            raise ValueError(f"Invalid reference visibility for {label}")
    _validate_distinct_references(references)
    motion_ok = True
    try:
        _validate_distinct_references(renders)
    except ValueError:
        motion_ok = False
    missing = [list(x) for x in sorted(expected - seen)]
    return {"schema": 1, "gaze_motion": motion_ok, "pass": motion_ok and not missing and all(v["pass"] for v in results.values()),
            "cases": results, "missing": missing}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("report", type=Path, help="New local output path")
    args = parser.parse_args(argv)
    try:
        if args.manifest.stat().st_size > 1024 * 1024:
            raise ValueError("Manifest exceeds 1 MiB")
        result = evaluate(json.loads(args.manifest.read_text()), args.manifest.resolve().parent)
        with args.report.open("x", encoding="utf-8") as stream:
            json.dump(result, stream, allow_nan=False, indent=2)
            stream.write("\n")
    except (KeyError, ValueError, OSError, TypeError) as exc:
        parser.exit(2, f"Invalid close-up evidence: {exc}\n")
    if not result["pass"]:
        print("Face detail gate failed; see the local report.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

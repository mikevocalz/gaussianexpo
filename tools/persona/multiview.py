"""Offline neutral 3D correspondence fitting and held-out reprojection.

The input is calibrated, reviewed correspondence data, not a video or a
checkpoint. Cameras use a common coordinate frame; their first two rows map
to pixel coordinates after division by the third homogeneous coordinate.
"""
import argparse
from itertools import combinations
import json
from pathlib import Path
import sys

import numpy as np


REGIONS = {"jaw", "skin", "hairline", "beard", "braids", "glasses"}


def _vector(value, shape):
    a = np.asarray(value, dtype=float)
    if a.shape != shape or not np.isfinite(a).all():
        raise ValueError(f"Expected finite data with shape {shape}")
    return a


def _project(camera, point):
    v = camera[:, :3] @ point + camera[:, 3]
    return v[:2] / v[2] if v[2] > 1e-9 else np.full(2, np.inf)


def _solve(observations):
    # Weighted inhomogeneous DLT with a fixed world frame. Normalize each
    # camera block, not each row, so both pixel axes retain equal weight.
    rows, rhs = [], []
    for p, uv, weight in observations:
        a = p[:2] - uv[:, None] * p[2]
        scale = np.linalg.norm(a[:, :3]) / np.sqrt(weight)
        if scale <= 1e-12:
            return None
        rows.append(a[:, :3] / scale)
        rhs.append(-a[:, 3] / scale)
    point, _, rank, singular = np.linalg.lstsq(np.vstack(rows), np.concatenate(rhs), rcond=None)
    if rank < 3 or singular[-1] < singular[0] * 0.04:
        return None
    return point


def _fit(observations, threshold):
    # Exhaustive pairs are bounded by the 12 fitting views allowed below.
    # Score with the full neutral fit set, never the held-out views.
    if len(observations) < 2:
        return None
    best = None
    for pair in combinations(observations, 2):
        point = _solve(pair)
        if point is None:
            continue
        residual = np.array([np.linalg.norm(_project(p, point) - uv) for p, uv, _ in observations])
        inlier = residual <= threshold
        if inlier.sum() < max(2, (len(observations) + 1) // 2):
            continue
        weights = np.asarray([w for _, _, w in observations])
        score = (int(inlier.sum()), float(weights[inlier].sum()), -float(np.median(residual[inlier])))
        if best is None or score > best[0]:
            best = score, inlier, point
    if best is None:
        return None
    point = _solve([o for o, keep in zip(observations, best[1]) if keep])
    if point is None:
        return best[2], best[0][0]
    count = sum(np.linalg.norm(_project(p, point) - uv) <= threshold for p, uv, _ in observations)
    if count < best[0][0]:
        return best[2], best[0][0]
    return point, int(count)


def reconstruct(manifest):
    """Return neutral tracks and per-view/per-region validation, with no I/O."""
    fit, holdout = {}, {}
    views = manifest["views"]
    if not isinstance(views, dict):
        raise ValueError("views must map frame IDs to camera records")
    for name, view in views.items():
        camera = _vector(view["projection"], (3, 4))
        # Canonicalize positive affine depth or right-handed pinhole K[R|t].
        scale = np.max(np.abs(camera[2]))
        if scale == 0:
            raise ValueError("Missing camera depth")
        camera = camera / scale
        sign = np.linalg.slogdet(camera[:, :3])[0] if camera[2,:3].any() else np.sign(camera[2,3])
        camera *= sign
        if np.linalg.matrix_rank(camera) != 3:
            raise ValueError(f"Invalid camera for {name}")
        if view["role"] == "fit":
            fit[name] = camera
        elif view["role"] == "holdout":
            holdout[name] = camera
        else:
            raise ValueError("Only neutral fit and holdout views are allowed")
    if not 3 <= len(fit) <= 12 or not 2 <= len(holdout) <= 12:
        raise ValueError("Require 3–12 neutral fitting views and 2–12 neutral holdouts")
    required = manifest.get("required_regions", ["jaw", "skin", "hairline", "beard", "braids"])
    if (not isinstance(required, list) or not required or len(set(required)) != len(required)
            or not set(required) <= REGIONS):
        raise ValueError("required_regions must contain distinct supported regions")
    threshold = float(manifest.get("threshold_px", 3))
    coverage = float(manifest.get("min_coverage", 0.85))
    minimum = manifest.get("min_region_tracks", 4)
    if not 0 < threshold <= 10 or not 0.8 <= coverage <= 1 or type(minimum) is not int or minimum < 3:
        raise ValueError("Invalid thresholds for inliers, held-out coverage, or support")
    cells = {(v, r): [0, []] for v in holdout for r in required}
    invalid_depth = set()
    points = {}
    tracks = manifest["tracks"]
    if not isinstance(tracks, dict) or not 1 <= len(tracks) <= 20000:
        raise ValueError("tracks must contain 1–20000 named correspondences")
    for name, track in tracks.items():
        region = track["region"]
        if region not in REGIONS:
            raise ValueError(f"Unknown region for track {name}")
        observations = {}
        for view, obs in track["observations"].items():
            if view not in views:
                raise ValueError(f"Unknown view {view}")
            uv = _vector(obs["xy"], (2,))
            w = float(obs.get("confidence", 1))
            if not 0 <= w <= 1:
                raise ValueError("Confidence must be between 0 and 1")
            if w >= .25:
                observations[view] = uv, w
        result = _fit([(p, *observations[v]) for v, p in fit.items() if v in observations], threshold)
        if result is not None:
            point, count = result
            points[name] = {"xyz": point.tolist(), "region": region, "fit_inliers": count}
        for v, p in holdout.items():
            if (v, region) not in cells or v not in observations:
                continue
            cell = cells[v, region]
            cell[0] += 1
            if result is not None:
                error = np.linalg.norm(_project(p, point) - observations[v][0])
                if np.isfinite(error):
                    cell[1].append(float(error))
                else:
                    invalid_depth.add((v,region))
    report = {}
    for (view, region), (expected, errors) in cells.items():
        ratio = len(errors) / expected if expected else 0
        p95 = float(np.quantile(errors, .95)) if errors else None
        report.setdefault(view, {})[region] = {
            "expected": expected, "evaluated": len(errors), "coverage": ratio, "p95_px": p95,
            "invalid_depth": (view,region) in invalid_depth,
            "pass": (view,region) not in invalid_depth and len(errors) >= minimum and ratio >= coverage and p95 is not None and p95 <= threshold,
        }
    passed = all(v["pass"] for regions in report.values() for v in regions.values())
    return {"schema": 1, "geometry_gate_pass": passed, "points": points, "holdout": report}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("result", type=Path, help="New private output path (not overwritten)")
    args = parser.parse_args(argv)
    try:
        if args.manifest.stat().st_size > 32 * 1024 * 1024:
            raise ValueError("Manifest exceeds 32 MiB")
        result = reconstruct(json.loads(args.manifest.read_text()))
        with args.result.open("x", encoding="utf-8") as stream:
            json.dump(result, stream, allow_nan=False, indent=2)
            stream.write("\n")
    except (ValueError, OSError, KeyError, TypeError, np.linalg.LinAlgError) as exc:
        parser.exit(2, f"multi-view input error: {exc}\n")
    if not result["geometry_gate_pass"]:
        print("Held-out geometry gate failed; see local result.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

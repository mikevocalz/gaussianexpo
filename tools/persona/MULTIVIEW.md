# Neutral multi-view geometry

An offline, CPU-only starting point inspired by the separation of static
identity and motion in [FlexAvatar++](https://arxiv.org/abs/2612.23969).
This is not the authors' model. It triangulates real tracked points from
a calibrated neutral turn and validates them against unused views. It does
not reproject photo textures, synthesize novel views, infer segmentation,
or produce a complete Gaussian scene.

## Run locally

Use Python 3.10+ with NumPy. Keep the capture, manifest and result in a
private directory outside the repository.

```sh
python3 -m pip install 'numpy>=1.26,<3'
python3 tools/persona/multiview.py private-turn.json private-fit.json
python3 -m unittest discover -s tools/persona -p test_multiview.py
```

Exit 0 means the geometric gate passed, 1 means it failed, and 2 means the
input or output could not be processed. On gate failure the report includes
diagnostic geometry; consumers must not treat it as approved geometry. The
command does not overwrite an existing report or contact a service.

## Input contract

- `views`: object keyed by unique frame ID. Include 3–12 `fit` views and
  2–12 `holdout` views. Each record holds `role` and a finite 3×4
  `projection` matrix from a shared neutral head coordinate frame to that
  frame's pixels. For perspective cameras the homogeneous depth is positive
  in front; use undistorted pixels. An affine camera can use
  `[0, 0, 0, 1]` as its last row. Use opposing angles, not neighboring
  duplicates. Calibrate holdout camera poses independently of the evaluated
  tracks; calibrating against those same tracks would leak the answers.
- `tracks`: object keyed by persistent 3D correspondence ID. Each record
  has `region` and `observations` keyed by frame ID, containing `xy`
  (pixel pair) and optional `confidence` (0–1, default 1). Omit occluded
  observations; confidence below .25 does not vote. A jaw silhouette
  moves across surface points as the view turns; do not treat arbitrary
  silhouette extrema as the same track. Use reliable surface
  correspondences. Check actual silhouettes separately by rendering.
- `required_regions`: defaults to jaw, skin, hairline, beard and braids.
  Use only regions present in the capture; add glasses for a glasses test.
  `threshold_px` defaults to 3, `min_coverage` to .85, and
  `min_region_tracks` to 4. Fix these before evaluating a capture.

The intended capture layout uses neutral front and left/right turns for
fitting; reserve additional left/right angles for validation. For each
held-out view and required region the report gives annotation support,
coverage, and the 95th-percentile reprojection error. Missing coverage,
ill-conditioned views, and bad regional fits fail rather than being
averaged into a whole-face score.

The next integration step is to produce reviewed/calibrated tracks from
the private capture, bind accepted neutral geometry to the avatar, and
compare independent render silhouettes, skin consistency, and beard and
braid depth. A synthetic geometry pass alone does not certify likeness,
material separation, or live animation.

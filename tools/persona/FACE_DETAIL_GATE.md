# Close-up face detail acceptance

Use this check in addition to a likeness review, not in place of it. It
checks whether parts of the rendered face are shaped and occluded correctly.
It does **not** generate anatomy, measure skin or iris color, infer speech,
certify glasses reflections, or prove that a capture looks like the person.

Run locally with Python 3.10+, NumPy and Pillow:

```sh
python tools/persona/face_detail_gate.py /private/face-cases.json /private/report.json
python -m unittest discover -s tools/persona -p test_face_detail_gate.py -v
```

Exit 0 requires all 60 cases, exit 1 means missing/failed checks, and exit 2
means invalid evidence. Reports are new files only. No network access is used.

## Evidence

Use the same fixed, aligned face crop for each reference/render pair.
The reference is a separately annotated held-out frame and the render ID
mask should come from the actual tested avatar at the same pose. Do not
label a synthetic fixture as capture evidence or paint rendered masks to
match the reference. Read-only material IDs qualify visibility, not
photometric quality. Keep captures and masks out of GitHub. For each eye or
mouth close-up retain the ordinary RGB render privately too, and review it
at native resolution for seam, clipping, glare and color issues.

Manifest example (illustrative single row, which will fail coverage):

```json
{
  "subject": "opaque-local-key",
  "frames": [{
    "subject": "opaque-local-key",
    "held_out": true,
    "view": "front",
    "case": "blink_left",
    "glasses": false,
    "reference_mask": "masks/reference-front-blink-left.png",
    "render_mask": "masks/render-front-blink-left.png"
  }]
}
```

All masks must be single-channel grayscale PNGs, 96–2048 px on each side,
with IDs below and without antialiased label edges. Zero means background,
skin or other unscored geometry. Use separate file paths for each image.

| ID | Part | ID | Part |
|---:|---|---:|---|
| 1 | Left iris | 8 | Lower lip |
| 2 | Right iris | 9 | Upper teeth |
| 3 | Left sclera | 10 | Lower teeth |
| 4 | Right sclera | 11 | Tongue |
| 5 | Left lid | 12 | Mouth cavity |
| 6 | Right lid | 13 | Visible glasses frames |
| 7 | Upper lip | | |

Use subject-relative anatomy labels and viewer-relative gaze directions.

- Front, left three-quarter and right three-quarter: neutral gaze, four
  gaze directions, each unilateral blink and both closed; smile, M/B/P
  closures, rounded vowel, wide vowel, L tongue position and tongue extension.
- All three views with glasses: neutral, left/right gaze and both closed.
- Comparison is per feature; a reference-visible feature needs IoU >= .60
  and a reference-hidden feature must not leak any labeled pixels. Required
  visible reference features need at least eight pixels. Frontal gaze
  references must change in the declared direction to avoid static tests.

The thresholds are initial engineering acceptance values, not clinically
validated metrics or a substitute for visual review.

# Multi-view material evidence

FlexAvatar++ motivates separating reconstruction from animation. This offline
GaussianExpo utility addresses only a narrower reconstruction problem: when
several registered, neutral views observe the same point, which samples can
safely contribute to its material and color? It is not the FlexAvatar++ model.

`tools/persona/material_evidence.py` provides `fuse_material_evidence` for
NumPy arrays of fitting-view sRGB samples, semantic labels, and confidence.
The capture pipeline supplies shared point correspondences and visibility.
Pass only training frames, not held-out frames. Pass a clean neutral frame as
the anchor; gains estimate relative exposure and white balance, not absolute
physical albedo or directional illumination.

- High-confidence, unclipped skin correspondences estimate per-view linear
  RGB gains. The robust anchored overlap graph allows indirect overlap.
- Skin, beard, braids, and eyewear vote independently for the point label.
  Disagreement withholds the label; disagreement among color observations can
  withhold color even when the label is stable.
- Eyewear receives a material label but no base color. Its observations cannot
  tint the skin. Under-supported, disconnected, and clipped observations
  don't fill missing RGB. Missing RGB is NaN; a caller must not pass it to
  the renderer or fill it using another material.
- Material `support` counts agreeing semantic observations, not accepted color
  samples. `calibrated` indicates anchor-connected views that passed the gain
  bound; `log_gain` is only usable where that flag is true.

This utility does not generate masks, fit depth, reconstruct hair or glasses,
modify the runtime, or qualify a likeness. Synthetic tests run locally without
footage, network, or a GPU after NumPy is installed:

```sh
python -m unittest discover -s tools/persona -p 'test_material_evidence.py' -v
```

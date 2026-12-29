# Offline GNM Head v4 capture

This is a Stage A command line tool. It creates a standard GLB for inspection.
There is no Body substitution, automatic model fetch or alternate renderer
selected when required inputs are missing. Existing v1 bundles are unchanged.
No native code imports the sidecar. The GLB is an export for platform testing
and does not register a new mobile loader.

Use Python 3.12, a C++17 compiler and [Google GNM](https://github.com/google/GNM)
at revision 69a73d4e70c0daacdb2af9e71cc8e52260868781.
Set GNM_SOURCE to the absolute path of that checkout. Use a private output
directory outside version control. Each view must be of the same person,
have equal dimensions after EXIF orientation, and contain one unobstructed face.
The first photo is the frontal view. The landmark detector selects the top face.

Supply the official v4_0 Google archives under MODELS and copy the model.tflite
and metadata.json pairs from each published tflite directory into the matching
local subdirectory. Use the published files unchanged. The fit checks hashes.

| Google model repository | Local path within MODELS |
| --- | --- |
| google/gnm-v4 | gnm_head.npz and gnm_openxr_head.npz |
| google/glr-v4 | glr_head_large/ |
| google/gmr-v4 | gmr_head/ |
| google/gnm-expression-mapper-v4 | gnm_head_pca_to_openxr/ |

Run from the root in an isolated CPU environment.

```sh
python -m pip install -r sidecar/requirements-head.txt
export PYTHONPATH="$GNM_SOURCE"
export JAX_PLATFORMS=cpu OPENBLAS_NUM_THREADS=1
c++ -std=c++17 -O3 -fPIC -shared sidecar/coverage.cpp -o sidecar/coverage.so
python sidecar/fit_head.py "$MODELS" "$OUT/fit.npz" "$FRONT" "$LEFT" "$RIGHT"
python sidecar/surface_capture.py "$MODELS" "$OUT/fit.npz" "$OUT/head.glb" "$FRONT" "$LEFT" "$RIGHT"
```

The fit uses Google GLR, camera-aware GMR, PnP initialization and the same-person
JAX fitting preset. The TFLite mapper takes 383 fitted coefficients to 68 controls.
The exported neutral identity uses the PCA Head's full identity basis. The
OpenXR variant supplies only the morph targets after topology checks. Never
copy the 253 identity coefficients into the 126-coefficient OpenXR variant.

Treat intermediate parameters, textures, GLBs and coverage maps as private.
Include Google's Apache 2.0 license and attribution when distributing derivatives.

The example expression clip is scripted. A real-time host must disable clip
playback while tracking. The texture contains captured illumination and cannot
be treated as a measured reflectance function. Eye and oral colors are
estimates. Missing hair geometry and unseen regions require further capture.
This export is independent of the RealityKit component. Apple's public
[component documentation](https://developer.apple.com/documentation/realitykit/gaussiansplatcomponent)
states that scene lighting does not affect the asset. Do not advertise
environment relighting for that path.

TODO(EXTERNAL) Validate the exported GLB on an Android XR headset with all 68
targets, neck and eye transforms and recorded tracking. Validate any future
relightable representation on a physical Vision Pro against a calibrated
multi-light capture and a runtime exposing per-splat light response.

For additional crown and under-jaw coverage, extract two clear video frames
of the same subject looking down and up. Run fit_head.py separately on these
two views with matching resolution. Append `--extra "$OUT/angles.npz" "$DOWN" "$UP"`
to the surface command using the same order as the second fit. Only the primary
fit defines identity. Extra views contribute color through their own depth tests
and a height mask. Remaining gaps use nearby observed surface colors. This is an
estimate, especially behind the ears and at the back of the scalp.

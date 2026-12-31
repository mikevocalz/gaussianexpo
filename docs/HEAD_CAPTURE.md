# Offline GNM Head v4 capture

This is a Stage A command line tool. It creates a standard GLB for inspection.
There is no Body substitution, automatic model fetch or alternate renderer
selected when required inputs are missing. Existing v1 bundles are unchanged.
No native code imports the sidecar. The GLB is an export for platform testing
and does not register a new mobile loader.

Use Python 3.12, a C++17 compiler and [Google GNM](https://github.com/google/GNM)
at revision aa3c1150a8b0ab75304cd8784a840accb5a47f0c.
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

## Skin refinement

`reconstruct_head.py` runs the [skin refinement](SKIN_REFINEMENT.md) stage after the
identity fit and Studio sampling and before the bundle is written. Its reference colours
come from the registered front, left and right photographs. Adjust it with
`--skin-refinement '{"strength": 0.8}'` or turn it off with `'{"enabled": false}'`.

## Pinned Google Head Prediction release

The source revision above provides the JAX fitter and predictor APIs. Head
Prediction uses GLR ViT-Large, GMR ViT-Large and the PCA-to-OpenXR mapper.
The release has no separate combined Head Prediction weight file. The
published v4_0 hashes match the previously supported local binaries.
Keep those valid weights. The official Body file remains separate from Head.

For an already populated Hugging Face cache, stage the four revisions listed
in [checkpoints.py](../sidecar/checkpoints.py) into a fresh directory.
The copy requires about 3.7 GB. No command downloads models or captures.

```sh
python sidecar/checkpoints.py "$MODELS" --stage-from-hub "$HF_HOME/hub"
python sidecar/checkpoints.py "$MODELS"
export PERSONA_BODY_MODEL="$MODELS/gnm_body.npz"
python sidecar/reconstruct_head.py --models "$MODELS" --out "$OUT/bundle" \
  --video "$VIDEO" --at 1.5 --at 9.5 "$FRONT" "$LEFT" "$RIGHT"
```

The standalone verifier requires Body. The existing photo-only path still
accepts Head-only installations. A present Body archive must match Google's
digest. Body consumers use PERSONA_BODY_MODEL independently. Head fitting
does not predict clothing, hands or a full-body identity.

For constant-frame-rate footage, choose distinct timestamps with an
unobstructed face. Each selected frame is aspect-padded to the oriented
photo dimensions, included in the same identity fit and used for texture
projection. Frames are temporary. This command does not generate speech.
Omit both video flags for the original photo workflow.

The [paired reader](../sidecar/data/ava256.py) expects local
[myned-ai/Ava256-FLAME-GNM](https://huggingface.co/datasets/myned-ai/Ava256-FLAME-GNM/tree/a2c0c1dbad14af7a551a4e128962c11c32aa2ecc)
archives. It joins frames by identifier in world millimeters. The dataset
uses GNM v3 topology. Never address v4 vertices with its indices.
TODO(EXTERNAL) Licensed local pairs and a validated v3-to-v4 correspondence
are required for vertex-level supervision. No training or dataset fetch runs.

TODO(EXTERNAL) The FlexAvatar++ project page supplies no loadable RMS, LRM
or MobileUNet weights. Integration requires official checkpoints, matching
inference code, preprocessing and UV/driver conventions. The separately
linked CVPR FlexAvatar code has a different model contract. Keep the
existing capture pipeline until compatible releases are available.

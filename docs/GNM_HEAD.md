# Local GNM Head v4 adapters

This sidecar uses already-loaded models. It never calls from_remote, installs
a wheel with bundled weights, or passes Python objects to the app.

1. Call verify_archives on the local v4_0 directory. The expected digests
   come from the [Google model card](https://huggingface.co/google/gnm-v4).
   This checks the two shape files only. The host must verify the provenance
   of predictor models and instantiate the matching Head variant separately.
2. For each portrait, call observe(rgb, detector=detector, glr=landmark_model,
   gmr=gmr_model, camera=intrinsics). Supply calibrated pinhole intrinsics
   for that image and the inference_with_camera_to_image GMR signature.
   Reject ambiguous photos. GLR and GMR have distinct crops.
3. Use the [GNM Prediction](https://github.com/google/GNM/blob/main/gnm/prediction/README.md)
   same_person_preset fitter upstream to obtain one 253-value identity from
   the observations. evaluate_views accepts this fitted identity and each
   observation's 383 expression coefficients, four axis-angle rotations and
   translation. The helper never estimates identity by averaging expressions.
4. Call udim_tiles on triangle_uvs_udim computed by the official shape API.
   The array is not present directly in the shape archive. Keep surface
   labels and topology hashes alongside tile IDs during fitting. Tile IDs
   alone do not identify left vs right or the lid margins.
5. export_openxr uses the forward mapper to produce 68 values from Head
   expressions for animation interchange. Keep the existing reverse
   projection for headset input when the basis is verified. Do not send
   Head coefficients to Body solely because both lengths are 383.

The adapter returns intermediate arrays inside Stage A. It does not write
a second interchange format. Packaging a Head rig still needs a validated
Head evaluator and compatible bundle integration.

TODO(EXTERNAL) Provide local v4_0 gnm_head.npz and gnm_openxr_head.npz,
versioned GLR Head with 729 landmarks, GMR Head with camera signature,
the PCA-to-OpenXR mapper, the matching Google runtime and reference outputs.
CPU tests exercise interface doubles, direction, malformed inputs, hash
rejection, shared identity and UV boundaries. No learned quality is implied.

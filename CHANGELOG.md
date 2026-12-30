# Changelog

## Unreleased

### Added
- Add [colocated voice and optional ACE speech baking](docs/COLOCATED_SPEECH.md) for OpenXR Head v4.
- Pin Google Head Prediction source and checkpoint revisions, validate local Body v4, fit selected video views alongside photos and read paired Ava256 FLAME/GNM evaluation frames.
- Added the [experimental portrait sidecar](docs/SIDECAR.md), CPU shape tests, refresh state and an explicit synthetic fixture. Trained weights are external.
- Added [Avatar Bundle v1](docs/AVATAR_BUNDLE.md), generated TypeScript and serde types, verified ingestion over Nitro, and a synthetic offscreen parity fixture.
- Added reusable XR projection output with optional full GNM expression detail and audio-clocked Nitro playback.
- Added optional Software Mansion spatial voice routing and horizontal headphone convolution. See [setup and limits](docs/SPATIAL_VOICE.md).
- Add optional triangle-specific GNM surface binding and CPU surface detail extraction. See [surface notes](docs/SURFACE.md).
- Added offline GNM Head predictor, UDIM and expression export adapters. See [local model requirements](docs/GNM_HEAD.md).
- Added [local Head v4 fitting and GLB export](docs/HEAD_CAPTURE.md) with skinning and 68 ordered OpenXR targets.
- Compile local GNM Head captures into v1 splat bundles, bind through Nitro and prepare UV motion inputs. See [Avatar Studio](docs/AVATAR_STUDIO.md).
- Add [optional TypeGPU head preparation](packages/avatar-gpu/README.md) for constrained splat budgets.
- Add [guided avatar capture](docs/GUIDED_CAPTURE.md) with a VisionCamera companion, directional voice cues, selective retakes and native review.
- Add an optional [cloud reconstruction worker](docs/CLOUD_RECONSTRUCTION.md) with approved-only bundle delivery for spatial clients.

### Changed

- **Breaking:** `GnmRig.setExpression`, `setRotations` and `setTranslation` are replaced by `GnmRig.commitFrame({ expression?, rotations?, translation? })`. It stores every field under one lock, so a rendered frame can no longer pair a new expression with an old pose. Omitted fields keep their last value. The C ABI swaps `gaussian_rig_set_expression`, `gaussian_rig_set_rotations` and `gaussian_rig_set_translation` for `gaussian_rig_commit_frame`, and `GAUSSIAN_ABI_VERSION` is now 3.
- **Breaking:** `GaussianView`'s `onError` now receives an `Error` instead of a string. Every native error message starts with a stable code (`[E_INVALID_ARGUMENT]`, `[E_FILE_INVALID]`, `[E_RELEASED]`, `[E_GPU_LOST]` or `[E_INTERNAL]`), and the new `getGaussianErrorCode(error)` reads it. In the C ABI, `GaussianStatus::Error` is replaced by one status per code, and `GAUSSIAN_ABI_VERSION` is now 4.
- `GaussianView` recovers from a lost GPU by opening a new surface once, keeping the scene and camera. If that fails, it reports `E_GPU_LOST` once and stays blank until the scene changes or it remounts. Before, iOS stayed blank silently until remounted, and Android recovered only on the next surface attach. The C ABI adds `GaussianFrame::Stopped`, and `GAUSSIAN_ABI_VERSION` is now 5.
- `loadHeadAvatar` and `loadAvatarBundle` dispose the scene or rig they loaded when the other load, validation or binding fails. Before, both leaked native memory. The example app now disposes avatars it replaces or drops, and only after the loop driving them has stopped.
- **Breaking:** `scene.bindToRig` resolves to a `RigBinding` instead of a number. It has `maxDistanceM`, `availableRegions`, `isStale` and `setRegionOpacity`, which moved off `GaussianScene`. When binds overlap, the last one called wins, even if it finishes first. A binding goes stale after a newer bind or `rig.setIdentity`, and then throws `E_BINDING_STALE`. Fading a region the rig lacks throws `E_REGION_UNAVAILABLE`. `loadHeadAvatar` and `loadAvatarBundle` also return `binding`. In the C ABI, `gaussian_scene_bind` writes a `GaussianBinding`, the new `gaussian_scene_binding_is_stale` and `gaussian_scene_set_region_opacity` take its ticket, and `GAUSSIAN_ABI_VERSION` is now 6.
- `expressionTrack` and `createHeadSpeechPlayer` size frames from `rig.expressionCount`: 68 floats for Head v4, 383 for Body v4. Any other rig throws. Before, `expressionTrack` rejected the Head that Avatar Studio exports, and `createHeadSpeechPlayer` rejected Body v4.
- Spec types (`Vector3`, `Quaternion`, `Alignment`, `LoadOptions`, `SplatFormat`, `UpAxis`, `PersonaRegion`, `Camera`) moved to one file each under `src/specs/types/`. They are still exported from the package root.



- Audited the native GaussianExpo runtime and mapped the proposed single-portrait Avatar Bundle pipeline, optional MobileUNet driving, rig fallback and verification requirements in [the Phase 0 architecture report](docs/ARCHITECTURE.md). Runtime behavior and dependencies are unchanged.

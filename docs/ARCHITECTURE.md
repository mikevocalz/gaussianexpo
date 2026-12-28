# GaussianExpo avatar architecture

Phase 0 audit · 2026-12-28 · [main at 59a8540](https://github.com/mikevocalz/gaussianexpo/tree/59a854045044ad5f5373f373074e7efd665066d4)

## Decision

Keep the native renderer and GNM Body v4 as the playback foundation. Add single-portrait creation offline. Ship a valid static avatar first, then make learned detail optional. The existing rig accepts expression coefficients. The missing pieces are portrait reconstruction, a calibrated mapping from driving signals to those coefficients, and per-splat residuals.

This report proposes attachment points. Phase 1 owns the wire format. No model, runtime dependency, schema or API is introduced here.

```mermaid
flowchart TD
  A["Single portrait"] --> B["Stage A • RMS-style canonical views"]
  B --> C["Feed-forward splats and GNM fit"]
  C --> D["Avatar Bundle"]
  E["Optional dynamic export"] --> D
  D --> F["Stage B • validate, decode and bind"]
  F --> G["GNM placements"]
  H["Driving parameters"] --> G
  H --> I["Optional residual inference"]
  F --> I
  I --> J["Update instances"]
  G --> J
  J --> K["Metal or Vulkan"]
```

Only the Avatar Bundle crosses the creation boundary, whether delivered locally or streamed. A phone can replay a prebuilt bundle offline. A live vector is a local driver input. No Python calls, checkpoint URLs or remote inference callbacks belong in the render loop. Scope covers single-image and prebuilt sources only.

## What runs today

All crate paths below start at `crates/<name>/src/`.

| Crate | Modules and responsibility | Integration point |
| --- | --- | --- |
| gaussian-core | `cloud.rs`, `splat.rs`, `camera.rs`, `sort.rs` hold cloud attributes, bounds, axes, camera and depth ordering. | Preserve source order independently of draw order. |
| gaussian-io | `lib.rs` dispatches to `ply.rs`, `spz.rs` and `splat.rs`. Binary 3DGS PLY and SPZ v2–v4 have signatures. Headerless 32-byte splats require explicit format. | Pass validated bytes through existing decode. Specify axes for PLY and splat. SPZ carries its own. |
| gaussian-gnm | `npz.rs`, `crop.rs`, `pack.rs`, `model.rs`, `binding.rs` cover conversion, runtime packs, evaluation and surface binding. CLI tools are `gnm-pack` and `gnm-demo-cloud`. | Reuse the pack reader and surface attachment. Keep model conversion offline. |
| gaussian-engine | `ffi.rs`, `registry.rs`, `rig.rs`, `scene.rs`, `view.rs` manage ABI handles, pending parameters, binding, upload state and drawing. | Validate bundles before publishing handles. Consume complete frame snapshots in SceneSync. |
| gaussian-render | `renderer.rs`, `surface.rs`, `image.rs`, `splats.wgsl` implement wgpu instances, presentation and offscreen rendering. | Reuse instance updates and offscreen tests. Preserve shaders and buffer layouts. |

### Load and bind

1. [Example loader](../example/src/persona.ts) resolves `mannequin.splat` with explicit y-up and `persona.gnmpack`. It loads the two buffers concurrently and awaits `scene.bindToRig(rig)`. The sample Worklets animation uses requestAnimationFrame.
2. [Public exports](../src/index.ts) expose GaussianScene, GnmRig and GaussianView. The Nitro v1 specs live in `src/specs/{GaussianScene,GnmRig,NativeGaussianView}.nitro.ts`. Nitrogen generates bindings. Extend the specs first and regenerate. Preserve the existing nightly pin in package.json.
3. `cpp/HybridGaussianScene.cpp` and `cpp/HybridGnmRig.cpp` bridge asynchronous loads through `cpp/GaussianEngine/gaussian_engine.h` to `gaussian_scene_load` and `gaussian_rig_load`. Rust calls Scene::decode and Rig::from_pack. A .gnmpack contains the rig model. Native binding computes the splat attachment separately.
4. Apply identity before binding when identityCount is nonzero. For baked identity, omit that setter. Preserve alignment scale, quaternion and translation. `gaussian_scene_bind` reaches Scene::bind and SurfaceBinding::new. The binding tracks rest-surface correspondence and returns a maximum distance for fit diagnostics. Keep independent bust, left-hand and right-hand opacity.
5. [GnmRig](../src/specs/GnmRig.nitro.ts) already exposes setIdentity, setExpression, setRotations and setTranslation. Use expressionCount and jointNames from the loaded pack. Rotations are bone-aligned axis-angle triplets in radians. Translation is in metres. A tracker vector cannot be assumed to match the GNM basis.

### Present a frame

[GaussianView](../src/GaussianView.tsx) passes sceneId, optional camera and readiness/error callbacks to NativeGaussianView. Preserve manual camera and automatic framing.

| Platform | Path to the engine |
| --- | --- |
| Apple | `apple/HybridNativeGaussianView.swift`, `GaussianMetalView.swift` and `LayerRenderer.swift` manage the CAMetalLayer and renderer queue. Entry is gaussian_view_create_metal. |
| Android | Under `android/src/main/java/com/margelo/nitro/gaussianexpo/`, HybridNativeGaussianView, EngineView and RenderThread drive `android/src/main/cpp/EngineView.cpp`. Entry is gaussian_view_create_android. |

Both call gaussian_view_render. View::render invokes [SceneSync::sync](../crates/gaussian-engine/src/scene.rs), which checks scene serial, scene version and evaluated pose version. A changed scene uploads its cloud. Changed poses update positions, rotations, scales and opacity through [SplatRenderer::update_instances](../crates/gaussian-render/src/renderer.rs). Invalid placements stay invisible. Preserve the unchanged-frame early return.

### Parallel work

[Open PR #13 at ac121c9](https://github.com/mikevocalz/gaussianexpo/pull/13) includes a private fitting/export toolchain under tools/persona, capture UI, expression calibration, gaze and createPersonaDriver in src/performance.ts. It is separate from the audited main revision. Recheck merge status before implementation. Reuse compatible calibration definitions and test cases. Keep all new model code in sidecar, avoid another JS per-frame solver and keep the existing receiver out of Stage B.

## Proposed layout and ownership

| Proposed path | Responsibility |
| --- | --- |
| `sidecar/pipeline.py`, `sidecar/reconstruct_single.py` | Orchestrate one portrait, canonical views, static reconstruction and rig fit. Only the bundle writer publishes output. |
| `sidecar/models/`, `sidecar/inference/` | RMS-style synthesizer and multi-view reconstructor, preprocessing, local or revision-pinned registry and deterministic CPU fixture mode. |
| `sidecar/data/`, `sidecar/training/` | Captured 3D adapter, pseudo-4D generator interface, loss definitions and training hooks. Stubs only. |
| `sidecar/bundle/`, `sidecar/dynamic/` | One writer against the shared schema. MobileUNet architecture, UV residual decoding, CPU shape tests and mobile export. |
| `packages/avatar-bundle/schema/`, `ts/`, `rust/`, `fixtures/` | One schema, generated TS, Rust serde and cross-language vectors. Explicitly register the Rust crate because Cargo currently selects crates/*. Check npm packaging because package.json uses an allowlist. |
| `native/driver/`, `native/inference/` | Proposed private C++ tick coordinator, bounded frame storage and optional inference adapter. Wire into Apple and Android build manifests and npm packaging when implemented. Expose only via Nitro. |
| `crates/gaussian-engine/src/bundle.rs`, `dynamic.rs` | Proposed loader and validated frame state. Extend ffi, scene sync and existing HybridObjects additively. Keep native ownership of each scene and its updates. |

## Phase 1 decisions to freeze

Prefer a directory first. Validate manifest version, source modality, provenance, byte lengths, checksums and bounded relative paths before loading. Reject unknown mandatory features. Publish the scene and rig together only after validation and binding succeed.

- Reuse splats.* and rig.gnmpack. Record format, axes, alignment and identity policy. Tie any residual index to the exact cloud, decoded count, rig and UV mapping. Decoding can skip records. Reject unsafe index mismatches instead of silently shifting every later delta.
- Reserve optional dynamic/ entries for indexed residuals, mapping metadata and an optional mobile graph. Specify scalar types, byte order, dimensions, channel semantics, UV orientation, units, coordinate space, neutral value and composition order. Cap resource use and verify every declared payload.
- Separate the container version from a named, versioned driver profile. Freeze the envelope and profile reference in Phase 1. Freeze ordered channels, normalization, neutral calibration and the GNM conversion in Phase 3. This avoids changing the container to add a concrete driving basis.
- Missing dynamic data uses the exact existing path. Unsupported optional acceleration uses the pure rig. A corrupt declared payload fails validation before activation. Keep the last valid scene available.

## Dependency recommendation

Candidates only. No dependencies installed. Obtain approval before adding a framework, accelerator runtime or mobile engine.

| Use | Proposed baseline | Reason and validation |
| --- | --- | --- |
| Sidecar CPU | Python 3.12, [PyTorch 2.8.0](https://pytorch.org/get-started/previous-versions/) CPU, torchvision 0.23.0 only if needed | Reproducible shape and fixture tests without a GPU. Proposed compatibility baseline, pending dependency review. |
| Stage A GPU | Same PyTorch version with CUDA 12.6 wheel (cu126) | TODO(EXTERNAL) NVIDIA runner with compatible driver, recorded GPU model, VRAM and a successful operator smoke test. Keep CUDA off mobile. |
| Mobile choice | [ONNX Runtime Mobile](https://onnxruntime.ai/docs/tutorials/mobile/) on both platforms | Start with CPU/XNNPACK parity. Evaluate Core ML execution provider on iOS and optional NNAPI on supported Android devices. [Android deprecated NNAPI in Android 15](https://developer.android.com/ndk/guides/neuralnetworks). Never require it. Pin the tested exporter, opset and runtime together after operator coverage checks. |
| Alternative | [ExecuTorch](https://docs.pytorch.org/executorch/stable/using-executorch-export.html) | Separate torch.export and backend lowering path to .pte with Core ML or XNNPACK. Revisit only if measured operator coverage, size or latency warrants a switch. Ship one engine. |

### Checkpoint to phone

1. Load an approved dynamic checkpoint by digest and architecture revision in the sidecar. Keep synthesis and reconstruction weights off the phone.
2. Export only the evaluation-mode dynamic branch with fixed batch one, named inputs and outputs, driver profile and UV layout. Compare ONNX CPU output against PyTorch using neutral, boundary and asymmetric inputs. Record tolerances and maximum errors before any optimization.
3. Verify operator support and partitioning on both platforms. Repeat parity tests after conversion or quantization. Package the verified graph and its index inside dynamic/ with manifest checksums. No separate model delivery channel.
4. Prepare a native session and fixed-size buffers at load. A native timer or JS tick signals time only. Map the same timestamped input to GNM pose and optional residuals. Decode UV deltas against stable splat indices, compose with fresh placements, then preserve binding fade and region opacity. Never accumulate deltas across frames.
5. Preserve GnmRig.setExpression(ArrayBuffer). Add a separate Nitro driver for higher-level parameters and applyDynamicFrame(buffer). Reject stale frames and wrong scene generations. Include dynamic revision in the upload check so residual-only motion renders. Avoid calling set_cloud on each tick.

**Allocation risk.** [Rig setters](../crates/gaussian-engine/src/rig.rs) currently copy slices with to_vec(). GPU buffer reuse alone cannot prove zero allocations. Use preallocated staging for the new stream, keep legacy behavior and measure native allocations, inference workspace and wgpu uploads after warm-up. Keep model evaluation off the render thread.

## Verification and external inputs

[Baseline CI run 52165205164](https://github.com/mikevocalz/gaussianexpo/actions/runs/52165205164) passed Rust engine, Nitro bindings and types, iOS app and Android app, including both launch checks. This is evidence for the audited main commit. It is not a new device benchmark. The [workflow](../.github/workflows/ci.yml) calls [fetch-gnm.sh](../scripts/fetch-gnm.sh), which downloads a model on cache miss. Use a preverified local cache for offline reruns.

| Phase | Acceptance evidence to collect |
| --- | --- |
| 1 | Manifest round-trip, checksum and invalid index rejection, CLI fixture using the same sample assets. Compare raw offscreen pixels byte for byte on the same backend, adapter, camera, pose and viewport for legacy vs no-dynamic loads. |
| 2 | CPU random tensor shapes and deterministic mock bundle ingestion. Explicit fixture provenance. No learned-quality claim. |
| 3 | CPU residual shapes, neutral output, export smoke graph, profile and UV correspondence tests. |
| 4 | Reuse gaussian-render/tests/pixels.rs and gaussian-engine/examples/snapshot.rs patterns. Separate cold decode and bind from warm apply, upload, sort and draw. Compare p50/p95, dropped frames, memory and allocations against the unchanged runtime. Exercise disabled inference, fading, camera changes and scene swaps. |
| 5 | Expo demo with prebuilt and portrait paths, CPU CI and an opt-in nightly with approved artifacts. Repeat simulator and emulator smoke checks for each phase. |

- TODO(EXTERNAL) Supply licensed RMS and reconstruction state dictionaries, architecture IDs, tensor signatures, image normalization, camera intrinsics/extrinsics conventions, GNM Body v4 fit metadata and digests.
- TODO(EXTERNAL) Supply a trained MobileUNet state dictionary with driver channel order, normalization, neutral calibration, UV atlas, residual scales, correspondence mapping and reference input/output tensors.
- TODO(EXTERNAL) For future training only, supply rights-cleared FaceCap-style calibrated multiview RGB, geometry and expression labels plus FaceGen-style identity-consistent pseudo-4D samples with synchronized poses, expressions, masks and camera metadata. Keep identity splits disjoint.
- TODO(EXTERNAL) For offline mobile reruns, provision the verified GNM Body v4 NPZ matching scripts/fetch-gnm.sh on both runners. For timing, record physical Apple Metal and Android Vulkan device models, OS, refresh rate, thermal state, resolution, splat count and baseline traces. Validate headset performance separately before claiming parity.

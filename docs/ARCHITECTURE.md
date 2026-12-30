# GaussianExpo avatar architecture

Phase 0 audit · 2026-12-28 · [main at 59a8540](https://github.com/mikevocalz/gaussianexpo/tree/59a854045044ad5f5373f373074e7efd665066d4)

## Decision

Keep the native renderer and GNM Body v4 as the playback foundation. Add single-portrait creation on a local or remote host. Ship a valid static avatar first, then make learned detail optional. The existing rig accepts expression coefficients. The missing pieces are portrait reconstruction, a calibrated mapping from driving signals to those coefficients, and per-splat residuals.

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
  J --> K["Native Metal or Vulkan"]
  J --> L["RealityKit"]
  J --> M["OpenXR Vulkan"]
  D --> N["Over budget • remote Stage B"]
  N --> O["Streamed presentation"]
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
4. Apply identity before binding when identityCount is nonzero. For baked identity, omit that setter. Preserve alignment scale, quaternion and translation. `gaussian_scene_bind` reaches Scene::bind and SurfaceBinding::new. The binding tracks rest-surface correspondence and returns a maximum distance for fit diagnostics. Each bind takes a ticket; only the latest requested bind is attached, and a ticket goes stale when a newer bind is requested or the rig's identity version changes. Region opacity goes through the binding and is refused for stale tickets and regions the rig lacks.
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

## Creation, refresh and driving

The table translates the papers into experiments. Their datasets, models and timings differ. None of the published results establishes GaussianExpo performance.

| Phase and source | GaussianExpo proposal | Test that would catch a regression |
| --- | --- | --- |
| 2 · [FlexAvatar++](https://pengc02.github.io/flexavatarpp/) | Generate canonical views from a single portrait, reconstruct a UV-aligned identity and fit GNM Body v4. Keep MobileUNet as the reference residual baseline for comparison. | Verify transforms, neutral pose, left/right orientation and reprojection against known synthetic views. |
| 2 · [RAGA](https://arxiv.org/abs/2611.29026) | Adapt full-body refresh to a head and optional bust. Fuse new same-person stills in canonical UV space with the original frozen decoder. | Compare before/after on unseen angles. Zero-weight and duplicate inputs must preserve the prior result. |
| 2 · [GHARP](https://machinelearning.apple.com/research/gharp-head-animation) | Separate expensive identity construction from localized runtime motion. Adapt the few-view method to synthesized views. Align shoulders and clothing before fusion when present. Pruning is a project policy. | Freeze identity under isolated blinks, speech and gaze. Measure jaw, hairline, garment seams and shoulder jitter across views. |
| 3 · [GauBlend](https://shaelynz.github.io/gaublend_project/) | Generate the canonical appearance and a compact blending basis offline with one-step diffusion. A lightweight per-frame expression encoder predicts coefficients. Combine basis terms in UV space and decode indexed deltas. | Compare basis vs MobileUNet with identical identity, camera, driver and GPU. Neutral weights must recover the static avatar exactly. |
| Optional · [GRMM](https://arxiv.org/abs/2509.02141) | Evaluate a morphable head prior offline for uncertain regions if weights and rights become available. | Check profile and rear-head coverage against GNM alone. Keep the native GNM fallback independent. |

**Composition risk.** These methods do not supply interchangeable weights. Use one canonical UV atlas and one owner of neutral geometry. Keep the fitted identity fixed when generating appearance. If the basis generator also predicts geometry, register it offline and reject mismatched topology. Compare against direct UV residuals before approving the combined approach. Do not double-apply jaw or eyelid motion already covered by GNM.

### Stage A ownership

- `sidecar/pipeline.py --mode local|remote` uses the same writer, registry revision and validation for both modes. Local runs on a user-controlled host. Remote requires an explicit destination and permission to transmit a portrait. Return a validated bundle or a job error. Never switch from local to uploading silently.
- `sidecar/refresh/` owns refresh(bundle, images). Retain per-texel feature sums and weight sums, decoder digest, UV version and observation IDs. Reject stale revisions, mismatched subjects and incompatible decoders. Ignore occlusions. Weight features by visibility and viewing angle, divide by accumulated weight and preserve prior values for uncovered texels. Reuse the same decoder without gradients. Treat additional images as independent observations. No video reconstruction or dense tracking.
- `sidecar/identity/` aligns the bust when present, prunes by projected contribution across yaw views and protects eyes, lips, hair and silhouette. Recompute the variant index, basis mapping and checksums after pruning or refresh. Publish the new revision atomically. Keep the previous valid revision for rollback.
- `sidecar/dynamic/` owns basis generation, the small expression encoder and export. `packages/avatar-bundle/driving/` holds canonical channel definitions and adapter metadata. All model source stays in sidecar. Stage B only consumes validated payloads and an optional compiled graph.

### Phase 1 capacity planning

Reserve target profiles and refresh state before freezing the schema. These are project budgets, subject to device qualification. A platform may accept less. Keep `face_tracks.*` reserved and inert. No tracking payload is required.

| Target | Backend | splatBudget | Target SH degree | Extra policy |
| --- | --- | ---: | ---: | --- |
| visionOS 27 | RealityKit | 150,000 | 1 | Pad buffer capacities to 256 bytes |
| Android XR | OpenXRVulkan | 300,000 | 1 | Negotiate stereo and foveation |
| Standalone | MetalNative on iOS, existing Vulkan on Android | 400,000 | 2 | Retain both current presentation paths |

Require actual SH degree ≥1 for new avatar bundles. [Legacy .splat](../crates/gaussian-io/src/splat.rs) decodes at degree zero. Keep legacy files working outside this profile. Use an existing SH-bearing PLY or SPZ for the positive bundle fixture and compare its direct and bundled renders. Test rejection of degree-zero bundles separately. Never invent higher-order coefficients. [The current renderer](../crates/gaussian-render/src/renderer.rs) can reduce SH degree to fit storage limits. Preflight the effective degree, per-buffer limits, padded bytes, basis storage and working memory before choosing a variant.

Reserve the refresh revision (initially zero), visibility-angle-weighted UV sums and a decoder fingerprint. Keep the sensitive accumulator optional in playback copies. A stripped bundle needs its original refresh-capable revision to resume. Reserve basis rank, tensor layout, UV mapping, expression profile ID, masks and graph digest within dynamic/. A refresh must invalidate stale dynamic frames even when the splat count stays the same.

## Native platform boundary

Propose a Rust `PlatformSplatBackend` trait under `crates/gaussian-engine/src/backend/` and thin adapters in `native/backends/`. Its responsibilities are capability discovery, resource preparation, fixed-capacity frame updates, presentation and release. Pass a read-only posed instance view, stable ID mapping, camera or per-eye views, generation and frame time. Keep backend handles private behind the C ABI and Nitro. Keep inference, sensor permissions and remote transport separate from presentation.

**First integration constraint.** SceneSync currently accepts a concrete SplatRenderer and View owns a SurfaceRenderer. A new trait alone cannot intercept those calls. Keep the current path intact. Add an opt-in snapshot producer for XR using the same binding placements and evaluated pose. Compare its output against the legacy instance stream, including collapsed triangles and opacity. Start with the existing native presentation adapter. Never require an offscreen wgpu upload just to populate RealityKit.

### RealityKit on visionOS 27

[Package.swift](../Package.swift) currently declares iOS 16 and [the podspec](../GaussianExpo.podspec) sets an iOS deployment target. Qualify a visionOS build slice, Nitro host support and Swift availability before enabling `native/backends/realitykit/`. Isolate device-only symbols at compile time. Simulator CI exercises a dots renderer, lifecycle and packing tests. Only physical Vision Pro results count for GaussianSplatComponent pixels.

| Phase 4 assertion | Source and test |
| --- | --- |
| Buffer descriptor correctness | [Apple's sample](https://developer.apple.com/documentation/visionos/rendering-gaussian-splats-with-realitykit) and [component](https://developer.apple.com/documentation/realitykit/gaussiansplatcomponent). Supply position, scale, normalized w-first rotation, opacity and SH. Round-trip a known anisotropic rotation, check stride and offsets, avoid applying scale and opacity activation twice. No custom splat shader. |
| Color and capacity | Test explicit sRGB with neutral studio lighting baked offline. Check channel swatches, transparent edges, zeroed padding and every capacity divisible by 256. Keep logical counts unpadded. Catch resource creation failure and fall back without losing the active scene. |
| Close-range visibility | Partition into 4×4×4 spatial cells, omit empty cells and preserve stable indices during animation. Compare against an unchunked control at 1 m and 40 cm with head turns. Reject missing facial regions, seams or overdraw. Track aggregate limits across cells. |

The padding, color and chunking recipe comes from [SplatStage device notes](https://github.com/ibrews/SplatStage/blob/main/claude-progress.md). Treat culling distances, simulator symbol absence and visual workarounds as SDK-specific hypotheses to retest. No fixed Apple-wide splat ceiling is assumed.

### OpenXRVulkan on Android XR

Use `native/backends/openxr-vulkan/` for OpenXR session, view and swapchain ownership. Keep the existing Android window surface for phone playback. Vulkan and OpenGL ES 3.1 are separate APIs. Mobile Forward and late view-extension callbacks are engine-specific terms. Implement their intent with a native Vulkan stereo path.

1. Negotiate Vulkan requirements and [runtime extensions](https://developer.android.com/develop/xr/openxr/extensions). Verify a compatible graphics device, queue, format and image usage. Prototype safe swapchain texture access before claiming wgpu interoperability.
2. Wait and begin frame, locate views at predicted display time, acquire and wait for images, render or resolve both eyes, synchronize GPU access, release images and end frame. Use multiview when supported and separate eye passes otherwise. Test session loss, resize, missing views and interrupted acquisition.
3. Sample the latest valid head pose near submission. Leave reprojection to the runtime. Filter expression jitter separately. Use gaze-driven per-eye LOD only with permission and supported capabilities. Fall back to supported fixed foveation or full resolution. Test asymmetric gaze, denial, revocation and stale samples.

### Driving and rendering fallback

Phase 3 freezes an application-owned ordered vector with ranges, neutral offsets and per-channel support masks. OpenXR vendors expose different sets. Map Android, FB, HTC and BD extensions by semantic names after runtime discovery. Validate [Jetpack FaceTrackingMode](https://developer.android.com/reference/androidx/xr/runtime/FaceTrackingMode) BLEND_SHAPES and FACE_TRACKING permission for the experimental Jetpack path. For native XR_ANDROID_face_tracking, check the extension, device capability and permission separately. Handle invalid regional confidence and missing channels.

Accept a paired iPhone ARKit stream, remote participant, reduced 16-float MediaPipe adapter or slider input. Never depend on wearer face access on Vision Pro. Validate timestamps, profile, sample length and finite values. On stream loss decay to neutral. Keep pure GNM playback available without inference or tracking.

**Over budget.** Offer a validated smaller variant or an authorized remote render session before allocating. A remote Stage B host loads the same bundle and receives timestamped controls. A media client presents rendered frames. This is a separate presentation transport, never a second sidecar asset format. On Vision Pro, [Foveated Streaming](https://developer.apple.com/documentation/foveatedstreaming) requires a compatible host and entitled client. Verify availability, session authorization and latency before routing. If streaming fails or is declined, retain the last valid local avatar or return a clear capacity error. Never transmit identity data implicitly.

## Dependency recommendation

Candidates only. No dependencies installed. Obtain approval before adding a framework, accelerator runtime or mobile engine.

| Use | Proposed baseline | Reason and validation |
| --- | --- | --- |
| Sidecar CPU | Python 3.12, [PyTorch 2.8.0](https://pytorch.org/get-started/previous-versions/) CPU, torchvision 0.23.0 only if needed | Reproducible shape and fixture tests without a GPU. Proposed compatibility baseline, pending dependency review. |
| Stage A GPU | Same PyTorch version with CUDA 12.6 wheel (cu126) | TODO(EXTERNAL) NVIDIA runner with compatible driver, recorded GPU model, VRAM and a successful operator smoke test. Keep CUDA off mobile. |
| Mobile choice | [ONNX Runtime Mobile](https://onnxruntime.ai/docs/tutorials/mobile/) on both platforms | Start with CPU/XNNPACK parity. Evaluate Core ML execution provider on iOS and optional NNAPI on supported Android devices. [Android deprecated NNAPI in Android 15](https://developer.android.com/ndk/guides/neuralnetworks). Never require it. Pin the tested exporter, opset and runtime together after operator coverage checks. |
| Alternative | [ExecuTorch](https://docs.pytorch.org/executorch/stable/using-executorch-export.html) | Separate torch.export and backend lowering path to .pte with Core ML or XNNPACK. Revisit only if measured operator coverage, size or latency warrants a switch. Ship one engine. |

### Checkpoint to mobile artifact

1. Load an approved dynamic checkpoint by digest and architecture revision in the sidecar. Keep synthesis and reconstruction weights off the phone.
2. Export only the evaluation-mode expression encoder and required basis mixing operations with fixed batch one, named inputs and outputs, driver profile and UV layout. Compare ONNX CPU output against PyTorch using neutral, boundary and asymmetric inputs. Record tolerances and maximum errors before any optimization.
3. Verify operator support and partitioning on both platforms. Repeat parity tests after conversion or quantization. Package the verified graph and its index inside dynamic/ with manifest checksums. No separate model delivery channel.
4. Prepare a native session and fixed-size buffers at load. A native timer or JS tick signals time only. Map the same timestamped input to GNM pose and optional residuals. Decode UV deltas against stable splat indices, compose with fresh placements, then preserve binding fade and region opacity. Never accumulate deltas across frames.
5. Preserve GnmRig.setExpression(ArrayBuffer). Add a separate Nitro driver for higher-level parameters and applyDynamicFrame(buffer). Reject stale frames and wrong scene generations. Include dynamic revision in the upload check so residual-only motion renders. Avoid calling set_cloud on each tick.

**Allocation risk.** [Rig setters](../crates/gaussian-engine/src/rig.rs) currently copy slices with to_vec(). GPU buffer reuse alone cannot prove zero allocations. Use preallocated staging for the new stream, keep legacy behavior and measure native allocations, inference workspace and wgpu uploads after warm-up. Keep model evaluation off the render thread.

## Verification and external inputs

[Baseline CI run 52165205164](https://github.com/mikevocalz/gaussianexpo/actions/runs/52165205164) passed Rust engine, Nitro bindings and types, iOS app and Android app, including both launch checks. This is evidence for the audited main commit. It is not a new device benchmark. The [workflow](../.github/workflows/ci.yml) calls [fetch-gnm.sh](../scripts/fetch-gnm.sh), which downloads a model on cache miss. Use a preverified local cache for offline reruns.

| Phase | Acceptance evidence to collect |
| --- | --- |
| 1 | Manifest round-trip, checksum and invalid index rejection, CLI fixture using identical SH-bearing sample bytes on both paths. Compare raw offscreen pixels byte for byte on the same backend, adapter, camera, pose and viewport for legacy vs no-dynamic loads. |
| 2 | CPU random tensor shapes and deterministic mock bundle ingestion. Explicit fixture provenance. No learned-quality claim. |
| 3 | CPU residual shapes, neutral output, export smoke graph, profile and UV correspondence tests. |
| 4 | Reuse gaussian-render/tests/pixels.rs and gaussian-engine/examples/snapshot.rs patterns. Separate cold decode and bind from warm apply, upload, sort and draw. Compare p50/p95, dropped frames, memory and allocations against the unchanged runtime. Exercise disabled inference, fading, camera changes and scene swaps. |
| 5 | Likeness, expression, refresh and XR device gates below. Record actual device, OS, SDK, runtime, permissions, active backend and fallback in docs/PLATFORM_MATRIX.md. |
| 6 | examples/avatar_demo Expo demo with prebuilt and portrait paths, CPU CI and an opt-in nightly with approved artifacts. Repeat simulator and emulator smoke checks for each phase. |

- TODO(EXTERNAL) Supply licensed RMS and reconstruction state dictionaries, architecture IDs, tensor signatures, image normalization, camera intrinsics/extrinsics conventions, GNM Body v4 fit metadata and digests.
- TODO(EXTERNAL) Supply a trained expression encoder, compatible basis generator, frozen refresh decoder, optional bust aligner and MobileUNet comparison checkpoint with driver channel order, normalization, neutral calibration, UV atlas, residual scales, correspondence mapping and reference input/output tensors.
- TODO(EXTERNAL) For future training only, supply rights-cleared FaceCap-style calibrated multiview RGB, geometry and expression labels plus FaceGen-style identity-consistent pseudo-4D samples with synchronized poses, expressions, masks and camera metadata. Keep identity splits disjoint.
- TODO(EXTERNAL) For offline mobile reruns, provision the verified GNM Body v4 NPZ matching scripts/fetch-gnm.sh on both runners. For timing, record physical Apple Metal and Android Vulkan device models, OS, refresh rate, thermal state, resolution, splat count and baseline traces. Validate headset performance separately before claiming parity.
- TODO(EXTERNAL) Provide a signed visionOS 27 device build with the Foveated Streaming Session entitlement, compatible provider and host, physical Vision Pro, and an Android XR headset with runtime extension logs. Record device pixel captures and streaming failure traces.
- TODO(EXTERNAL) Provide licensed ArcFace and LPIPS weights with preprocessing revisions, consented held-out views and expression reference curves, a refresh split with unseen high-yaw views, and a named desktop GPU with fixed benchmark settings. Use Ava-256 only with suitable rights.

### Acceptance targets, not measured results

| Gate | Measurement |
| --- | --- |
| Phase 2 creation and refresh | At most 2 s creation and 50 ms per animation frame on the designated desktop GPU. Report cold and warm runs separately. Compare PSNR on identical held-out views before and after refresh. Require gains of at least 0.4 dB overall and 0.6 dB at absolute yaw ≥135°. |
| Phase 3 basis | At least 100 animation updates per second on desktop. Report synchronized inference, mixing and full presentation separately. Never extrapolate desktop throughput to a headset. |
| Phase 5 identity | ArcFace cosine to source at −45°, 0°, 45°, 90° and 135°. Record detection coverage, missing faces and change from frontal to profile. Calibrate frontal minimum and permitted drop using consented data before enabling a pass. Inspect hair, glasses, skin, jawline and profile silhouettes separately. |
| Phase 5 motion | Compare commanded and realized channel ranges, cross-region leakage and frame-to-frame LPIPS variance at 90 FPS. Establish the flicker threshold from reference clips. Mark uncalibrated gates pending. |
| Phase 5 refresh and XR | Separately require ≥0.4 dB gain at ≥135° after 30 seconds of additional observations. Retain the stricter full refresh test. Verify 1 m and 40 cm scenes, buffer assertions, peak memory and effective SH degree per device. |

### Engineering responsibilities

| Owner | Skills and review responsibility |
| --- | --- |
| Reconstruction lead | PyTorch, CUDA, multi-view geometry, OpenCV, camera calibration and differentiable rendering. Review RAGA and GHARP assumptions against single-portrait evidence. |
| Expression lead | UV mapping, one-step diffusion, blendshape calibration, MobileUNet and ONNX export. Own neutral parity and localized motion. |
| Apple graphics lead | Swift, Metal, RealityKit buffer packing, signing, physical headset captures and stream recovery. |
| Android XR graphics lead | Vulkan, OpenXR frame timing, multiview, image synchronization, tracking permissions and foveation. |
| Runtime lead | Rust, C ABI, Nitro v1, Expo SDK 59, bounded memory, lifecycle and mobile CI. |
| Evaluation lead | Identity and motion metrics, held-out splits, headset scenes, reproduction logs and release gates. |

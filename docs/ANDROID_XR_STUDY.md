# Android XR face-driving study

This study defines what GaussianExpo can implement without copying a third-party likeness system. It separates public OpenXR behavior, first-party open-source GNM conversion behavior, and static observations from the Google Likeness/Doppel package.

## Targets, authorization and mode

| Target | Mode | Authorization/status | What was inspected |
| --- | --- | --- | --- |
| Khronos `XR_ANDROID_face_tracking` specification | Public documentation | No special authorization needed | Extension function/state shape, 68 parameter order, validity semantics |
| AndroidX `FaceTester` reference | Public documentation | No special authorization needed | Simulated validity and tracking-state contract |
| Google GNM repository and OpenXR conversion documentation | Public Apache-2.0 source/documentation | No special authorization needed | Conversion architecture, not proprietary APK logic |
| `com.google.android.apps.vr.doppel_2026.10.18-2273_...apkm` | Craft Anything 0.7.0, Deep mode enabled, static analysis only | User-stated authorization recorded in the investigation | Package inventory, manifest metadata, selected bytecode and native strings/pseudocode |
| XR Blocks GNM sample | Public first-party source | No special authorization needed | Reference architecture only |

The APKM SHA-256 is `b267100f065caaa5c63beb83b1ec8fffe1b1fdf7acf48b69593cc48e7d107f79`. Its `info.json` identifies Likeness (beta), package `com.google.android.apps.vr.doppel`, version `2026.10.18`, version code 2273, arm64-v8a, minimum API 32. Craft Anything verified the base APK's v3 signature cryptographically; the signer certificate SHA-256 was `84468b91530edb3765de0bb71d2658f7f74921563a5d7cfc3697ddf31db84e27`. Signature verification is package-authenticity evidence, not permission to copy implementation.

Ghidra was not installed. Native pseudocode therefore came from Craft Anything's built-in decompiler fallback and is treated as lower-confidence inferred evidence.

## Public reference findings

| ID | Finding | Evidence |
| --- | --- | --- |
| AXR-P-001 | `XR_ANDROID_face_tracking` reports 68 normalized blendshape weights in the exact `XrFaceParameterIndicesANDROID` order. `XrFaceStateANDROID` also carries region confidences, tracking state, sample time and validity. | [Khronos parameter indices](https://registry.khronos.org/OpenXR/specs/1.1/man/html/XrFaceParameterIndicesANDROID.html), [parameter count](https://registry.khronos.org/OpenXR/specs/1.1/man/html/XR_FACE_PARAMETER_COUNT_ANDROID.html), [face state](https://registry.khronos.org/OpenXR/specs/1.1/man/html/XrFaceStateANDROID.html) |
| AXR-P-002 | Android XR face tracking is opt-in. Applications configure blendshape mode and must declare/request the dangerous `android.permission.FACE_TRACKING` runtime permission before relying on face tracking. Capability support and permission are separate gates. | [ARCore for Jetpack XR face tracking](https://developer.android.com/develop/xr/jetpack-xr-sdk/arcore/face), [FaceTrackingMode](https://developer.android.com/reference/kotlin/androidx/xr/runtime/FaceTrackingMode), [XR permissions](https://developer.android.com/develop/xr/permissions) and the OpenXR extension contract |
| AXR-P-003 | AndroidX `FaceTester` exposes mutable blendshape values, confidence values and `isValid`. When `isValid` is false, the values are ignored and tracking is paused. | [FaceTester API reference](https://developer.android.com/reference/kotlin/androidx/xr/arcore/testing/FaceTester) |
| AXR-GNM-001 | Google's Apache-2.0 GNM conversion documentation says OpenXR-to-PCA conversion is a regularized least-squares projection between GNM HEAD and OPENXR_HEAD expression bases. PCA-to-OpenXR uses a learned LiteRT mapper; eye-look OpenXR parameters are filled from eye joint rotations when supplied. | [GNM conversion README](https://github.com/google/GNM/blob/main/gnm/shape/conversion/README.md) |

## Artifact findings

These are the settled Craft Anything findings. Evidence IDs refer to the investigation ledger; they are stable citations inside this document, not proof of runtime behavior.

| ID | Finding | Confidence | Evidence IDs |
| --- | --- | --- | --- |
| fnd_1 / AXR-D-001 | The authorized artifact contains AndroidX OpenXR runtime classes and native OpenXR runtime libraries. Its native `arcore.openxr` library stores the `XR_ANDROID_face_tracking` extension name and resolves `xrGetFaceStateANDROID` and `xrGetFaceCalibrationStateANDROID`; static strings do not prove the app exercises that path at runtime. | Observed static artifact; runtime use unproven | `ev_0f4b6a6caa883f9e46102127542e66d0763eff63282a2eae748aa4d5ed5790fb`, `ev_08c70f4705275636c985d293b7dd8eaa6f22a485fe7378eb5b46f6ca71f917ca`, `ev_d6a8e4514c771ba77240582dbf0680acd86b536f7ca937535c08c7e8b92ebb79`, `ev_0d6a884dd0b55402d7648df041a24c3fa4ea6d7d92d98768e9cbd259b15b8b3f` |
| fnd_2 / AXR-D-002 | In `androidx.xr.arcore.openxr.OpenXrFace.update` bytecode, a null native face state sets `trackingState=PAUSED` and `isValid=false`. For non-null state, parameters and confidences are copied only while `trackingState==TRACKING`; `isValid` is copied separately. Consumers must gate residuals on both tracking state and validity. | Observed bytecode | `ev_c542a151f021bed95e57871e27dea1cad11a7a9861d30d3efe094018bf11c4ea` |
| fnd_3 / AXR-D-003 | The APKM inventory shows a separate likeness/ML pipeline: MediaPipe/RealVatar assets, face detector/mesh TFLite files, large compressed PCA assets, and split APKs whose large encoder/decoder payloads are stored as `.encrypted` files. File names and sizes are architecture evidence only. | Observed inventory | `ev_0a9cece758af581c5bc0d01a8decc2e919f01ad61f8ba6e1d24ae5a5c6a7da92` |
| fnd_4 / AXR-D-004 | The base APK targets SDK 37 with minimum SDK 32, uses the `com.android.extensions.xr` library, and declares `CAMERA` but not `android.permission.FACE_TRACKING` in the base manifest. This target-specific packaging observation does not override the public runtime-permission requirement. | Observed manifest metadata | `ev_64144097b7d7f6eb853fbf59aded1dfe1352ef7865605738baa0f9de07fc78c4` |
| fnd_5 / AXR-D-005 | The native OpenXR support library statically registers `XR_ANDROID_face_tracking` among optional extension descriptors. Its configuration routine logs plane, hand, head, depth, then face-tracking configuration in that order. This suggests optional capability negotiation inside broader session setup, not a mandatory cross-app ordering. | Inferred; decompiler fallback | `ev_1288e668c5caf69d6734326ecf5892631086aff69b770b8cba2b54bc32545b3a`, `ev_8c6c279582fe935b046925b38fc8c4f46b5252837e62e9f9927c7c2ec3d9fc6e` |

## Implemented assertions and traceability

The new `gaussian-xr` crate turns the study into executable Rust assertions. The assertion IDs are stable test names; the finding IDs explain why each behavior exists.

| Assertion | Location | Traceability | Status |
| --- | --- | --- | --- |
| AXR-A-001 | `crates/gaussian-xr/tests/openxr_backend_assertions.rs` | AXR-P-001 | Implemented: preserves the 68-channel order and three confidence regions. |
| AXR-A-002 | same | AXR-P-001 | Implemented: rejects wrong lengths, non-finite values and out-of-range normalized inputs. |
| AXR-O-001 | same | AXR-P-002, fnd_5 | Implemented as the native OpenXR startup policy: extension, system support, permission, session, tracker, calibration, then polling. This is not a claim that every Android XR app uses the same application-level ordering. |
| AXR-O-002 | same | AXR-P-002 | Implemented: unsupported native tracking selects the MediaPipe fallback branch. |
| AXR-O-003 | same | AXR-P-002, fnd_4 | Implemented: missing runtime permission is an explicit permission step rather than a silent fallback. |
| AXR-O-004 | same | AXR-P-002 | Implemented: the Jetpack path configures `FaceTrackingMode.BLEND_SHAPES` before getting the user face. |
| AXR-F-001 | `crates/gaussian-xr/tests/face_tester_ci.rs` | AXR-P-003, fnd_2 | Implemented: invalid FaceTester input is paused and does not drive the rig. |
| AXR-F-002 | same | fnd_2 | Implemented: invalid frames hold the last valid pose, then fade to neutral. The hold/fade frame counts are GaussianExpo policy, not copied platform behavior. |
| AXR-F-003 | same | AXR-P-003, fnd_2 | Implemented: valid tracking resumes live output after a pause. |
| AXR-G-001 | `crates/gaussian-xr/tests/gnm_projection_assertions.rs` | AXR-GNM-001 | Implemented: projection uses 68 OpenXR rows and GNM PCA columns. |
| AXR-G-002 | same | AXR-GNM-001 | Implemented: malformed/non-finite projection matrices are rejected. |
| AXR-G-003 | same | AXR-GNM-001 | Implemented: generated little-endian row-major matrices load into the projection boundary. |
| GAP-R-001 | `crates/gaussian-xr/tests/render_policy_assertions.rs` | No artifact finding | Deliberate safety policy: viewing distances at or below 0.5 m select a chunked near-field path. This is not parity evidence and is not yet wired into the renderer. |

## What was deliberately not copied

- No encrypted split payload was decrypted, opened or copied.
- No proprietary RealVatar/MediaPipe weights, compressed PCA assets, training data, private blendshape data or fitting logic were extracted.
- No license, entitlement, permission or feature gate was bypassed.
- No decompiled control flow was copied into GaussianExpo.
- The Doppel package was not executed and no device state was changed.
- The GNM conversion boundary uses the public Apache-2.0 conversion architecture, but this repository does not yet embed the generated conversion matrix or model data.

## Explicit gaps

1. There is no stereo OpenXR/Vulkan backend yet. The crate added here is a platform-independent policy/adaptation layer, not a headset renderer.
2. `scripts/generate-openxr-projection.py` can generate a pinned 68 × 383 matrix from public GNM HEAD and OPENXR_HEAD v4 assets. The verified output SHA-256 is `9c8c2c8e3b1713c6eae68fbdeaffc841a9de7f4cd382dc45a747e2334768e58a`, but the generated matrix is not committed as a runtime asset. It is a HEAD conversion artifact; reuse for GaussianExpo's BODY rig still needs numerical and visual validation.
3. The current GNM pack path does not yet carry an OpenXR projection matrix into the Nitro/TypeScript runtime.
4. The MediaPipe fallback is a selected backend branch only; camera inference is not implemented here.
5. The 0.5 m near-field policy has no Doppel parity evidence and is not integrated with splat rendering.
6. No physical Android XR headset, Android device, OpenXR runtime or GPU performance measurement has been run.
7. Ghidra was unavailable, so native pseudocode findings remain lower-confidence static inference.
8. Confidence values are validated and carried through the canonical frame, but no confidence-drop threshold is implemented yet. A correct policy needs evidence-backed channel-to-region semantics; guessing one could freeze valid mouth or eye motion.
9. `XR_ANDROID_face_tracking_data_source` and audio/multimodal face data sources are not implemented or evaluated. The target's `RECORD_AUDIO` permission is packaging evidence only, not proof of audio-driven face tracking.
10. No evidence was found for proprietary near-distance LOD behavior, splat budgets, Likeness visual quality targets, or the app's actual runtime use of face tracking. Those remain open questions rather than fabricated requirements.

## Legal audit note

Deep mode was used only after user-stated authorization and only for static inspection. Clean room/Deep mode is an analysis policy, not a licence. This document is the audit trail for what was inspected and what was intentionally excluded.

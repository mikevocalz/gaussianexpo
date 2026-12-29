# Platform matrix

This matrix separates shipped behavior, host-only policy code and planned Android XR work. "Tested" means the stated CI or unit-test evidence exists; it does not imply physical-device qualification.

## Rendering and runtime

| Capability | Android phone/emulator | Android XR headset | iOS simulator/device | Desktop/web |
| --- | --- | --- | --- | --- |
| Native flat Gaussian-splat view | Tested on API 35 x86_64 emulator with software graphics | Not implemented | Tested on arm64 iOS simulator | Not implemented |
| Vulkan surface | Tested through Android CI | Not implemented; no OpenXR/Vulkan session backend | Not applicable | Not implemented |
| Metal surface | Not applicable | Not applicable | Built and exercised in simulator CI | Not shipped as a desktop product |
| Stereo/headset rendering | Not implemented | Not implemented | Not implemented | Not implemented |
| Physical-device performance/memory budget | Not published | Not published | Not published | Not applicable |

## Face driving

| Capability | Current status | Evidence/verification | Gap |
| --- | --- | --- | --- |
| Canonical 68-channel Android XR schema | Implemented in `gaussian-xr` | `AXR-A-001`, `AXR-A-002` host unit tests | Not exposed through Nitro yet |
| Face validity/tracking-state gate | Implemented in `gaussian-xr` | `AXR-F-001` through `AXR-F-003` host unit tests | Not connected to a live tracker |
| FaceTester-compatible CI simulation | Implemented as deterministic Rust simulation | Same tests run without a headset | Not the AndroidX `FaceTester` runtime class |
| Android XR capability/permission selection policy | Implemented in `gaussian-xr` | `AXR-O-001` through `AXR-O-004` host unit tests | No Kotlin/OpenXR runtime integration |
| MediaPipe fallback | Policy branch only | `AXR-O-002` proves selection behavior | Camera inference and fallback fitting are absent |
| OpenXR-to-GNM PCA projection boundary | Implemented in `gaussian-xr`; generation script verified once locally | `AXR-G-001` through `AXR-G-003` host unit tests | Matrix is generated for GNM Head but not committed, packed, validated for Body or wired into the runtime |
| GNM rig expression application | Existing GNM evaluator accepts coefficient arrays | Existing Rust golden tests and example animation | Semantic OpenXR conversion is not wired into the example |
| Confidence values | Validated and carried through canonical frames | Adapter host tests | No confidence-drop threshold; channel-to-region policy is not evidence-backed yet |
| Close-viewing chunked LOD policy | Policy function only | `GAP-R-001` host unit test | No renderer integration and no parity evidence |

## Platform support statements

| Platform | Supported starting point today | Not supported today |
| --- | --- | --- |
| Android | Native RN/Expo development build, Vulkan/wgpu flat view, emulator CI | OpenXR session, stereo rendering, native face tracking, headset validation, physical-device performance claims |
| Android XR | None as a shipping target | Everything headset-specific remains planned; the Rust adapter/policy layer is platform-independent host code |
| iOS | Native RN/Expo development build, Metal/wgpu flat view, simulator CI | Physical-device qualification, stereo rendering, platform face-tracking adapter |
| macOS/visionOS | Host Rust tests only | Shipping renderer or XR runtime integration |
| Web/desktop | None | No WebView/WebGL fallback is provided |

## Likeness QA gates

| Metric | Gate | Current result |
| --- | --- | --- |
| Android XR channel order | Adapter must preserve all 68 public OpenXR indices and reject malformed input | Passes host tests `AXR-A-001` and `AXR-A-002` |
| Paused/invalid tracking handling | Invalid or paused input must not write new residuals; output holds last valid pose briefly, then fades to neutral | Passes host tests `AXR-F-001` through `AXR-F-003`; exact frame counts are deliberate GaussianExpo policy |
| Capability-query behavior | Backend selection must distinguish unsupported tracking, missing permission and successful native setup | Passes host tests `AXR-O-001` through `AXR-O-004`; not yet exercised against a real runtime |
| OpenXR-to-GNM conversion | Conversion must use a validated 68 × expression-length projection matrix | Passes synthetic host tests `AXR-G-001` through `AXR-G-003`; generation script reproduces pinned 68 × 383 matrix hash, but runtime wiring is still open |
| 40–50 cm artefact avoidance | No parity claim may be made without target/runtime evidence | Open. `GAP-R-001` is only a conservative local policy and is not renderer integration |
| Audio/multimodal face data source | Requires `XR_ANDROID_face_tracking_data_source` design and permission review | Open; not implemented or evaluated |
| Headset behavior parity | Requires Android XR hardware or AndroidX `FaceTester` runtime integration | Open; no headset run exists |
| Visual likeness quality | Requires controlled captures, camera/headset runs and human or perceptual evaluation | Open; the mannequin example tests deformation and rendering, not likeness |

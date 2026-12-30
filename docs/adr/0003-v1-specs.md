# ADR 0003: Nitro specs for the v1 API

**Status:** Accepted
**Date:** 2026-12-30
**Builds on:** [ADR 0001](0001-public-api.md) (D1 to D13 and the target shape)

## Context

ADR 0001 settled what the API does. This record settles the exact Nitro specs, checked against `nitrogen` 1.0.0-nightly.145 (the version in `package.json`). Skills applied: Margelo `api-design` and `build-nitro-modules` at `d774c5108c38`, read from a clone and not installed.

## Validation

The complete spec below was written to `src/specs/` and run through `npx nitrogen` on 2026-12-30. Result (**host test**): all 6 HybridObjects generated with no warnings. Checked in the generated C++:

| Construct | Generated as | Source |
| --- | --- | --- |
| `BundleSource.read` (JS callback returning a Promise) | `Callback<Promise<ArrayBuffer>(const std::string&, double)>` | `nitrogen/generated/shared/c++/include/GaussianExpo/BundleSource.hpp` |
| Optional buffers in `RigFrame` (D4) | `std::optional<ArrayBuffer>` | `.../RigFrame.hpp` |
| `onError(error: Error)` on the view (D5) | Swift `Callback<(any Error), Void>`; Kotlin equivalent | `.../apple/swift/HybridNativeGaussianViewSpec.swift` |
| HybridObject properties on `Avatar` (C++ to C++) | `std::shared_ptr<HybridGaussianSceneSpec>` and similar | `.../HybridAvatarSpec.hpp` |
| `static load` | Registered through `HybridClass` (`gaussianexpo.Avatar`) | `nitrogen/generated/shared/javascript/Avatar.cjs` |

## Decision

### HybridObjects

```ts
class Avatar {                                   // new
  static load(source: BundleSource, options: LoadAvatarOptions): Promise<Avatar>;
  readonly profile: AvatarProfile;               // 'head-v4' | 'body-v4'
  readonly scene: GaussianScene;
  readonly rig: GnmRig;
  readonly binding: RigBinding;
  createDriver(options: AvatarDriverOptions): AvatarDriver;
}
class AvatarDriver {                             // new; replaces six JS drivers (D10)
  update(input: DriverInput): void;
  reset(): void;
}
class RigBinding {                               // new; owns what was on GaussianScene (F9)
  readonly maxDistanceM: number;
  readonly availableRegions: PersonaRegion[];
  readonly isStale: boolean;                     // F5
  setRegionOpacity(region: PersonaRegion, opacity: number): void;
}
class GaussianScene {
  static load(data: ArrayBuffer, options?: LoadOptions): Promise<GaussianScene>;
  readonly id: number;                           // now @internal (D3)
  readonly splatCount, skippedCount, shDegree: number;
  readonly min, max: Vector3;
  bindToRig(rig: GnmRig, alignment?: Alignment): Promise<RigBinding>;   // was Promise<number>
  // removed: setRegionOpacity (moved to RigBinding)
}
class GnmRig {
  static load(data: ArrayBuffer): Promise<GnmRig>;
  readonly identityCount, expressionCount: number;
  readonly jointNames: string[];
  setIdentity(coefficients: ArrayBuffer): void;  // now marks bindings stale
  commitFrame(frame: RigFrame): void;            // new (D4, F1)
  // removed: setExpression, setRotations, setTranslation
}
class NativeGaussianView /* @internal */ {
  sceneId?: number;
  camera?: Camera;
  background?: Color;                            // new (F13)
  onReady?: () => void;
  onError?: (error: Error) => void;              // was (message: string) (D5)
}
```

### Structs and unions, one per file in `src/specs/types/`

`AvatarProfile`, `BundleTarget` (`'visionOS27' | 'androidXR' | 'standalone'`, the manifest's own keys), `BundleSource` (`manifest`, `read`; the `sha256` callback is gone, D9), `LoadAvatarOptions` (`target`, `maxSplatCount?`), `RigFrame`, `DriverInput` (`timeSeconds`, `face?`, `gaze?`, `hands?`, `pose?`), `FaceSample` (`weights`, `trackedChannels?`), `GazeSample`, `EyeDirection` (`yawRadians`, `pitchRadians`), `HandsSample`, `HandSample` (`orientations`, `orientationValid`), `XrHandJoint` (26 OpenXR joints in spec order), `HandSide`, `HandBinding`, `PoseSample` (`rotations?`, `translation?`, `expressionWeights?`), `SpeechTrack` (`frames`, `framesPerSecond`), `ExpressionTarget`, `AvatarDriverOptions` (`speechTrack?`, `handBindings?`, `expressionTargets?`), `Camera` (`position`, `target`, `up?`, `verticalFovRadians`, `nearM`, `farM`), `Color`, plus the existing `Vector3`, `Quaternion`, `Alignment`, `LoadOptions`, `SplatFormat`, `UpAxis` and `PersonaRegion`, moved to their own files.

### Not in a spec

- `GaussianView` (React component, D3) gains every `ViewProps` accessibility prop (F12), and `onError(error: Error)`.
- `getGaussianErrorCode(error: unknown): GaussianErrorCode | undefined` reads the bracketed code from anywhere in the message (D5). It is a plain function in its own file, not a facade over a HybridObject.
- `GaussianErrorCode`: `E_MANIFEST_INVALID`, `E_ASSET_READ`, `E_HASH_MISMATCH`, `E_CLOUD_TOO_LARGE`, `E_PROFILE_UNSUPPORTED`, `E_INVALID_ARGUMENT`, `E_RIG_OWNED`, `E_REGION_UNAVAILABLE`, `E_BINDING_STALE`, `E_TIME_REWOUND`, `E_GPU_LOST`, `E_FILE_INVALID`, `E_RELEASED` and `E_INTERNAL`.
  - The last three were added in slice 2. The engine already fails in those three ways (an undecodable splat or rig file, a released handle, a panic), and none of the other codes describes them.
  - A code joins the exported union in the slice that first raises it, so the union never lists a code nothing produces.

### Deleted exports

`loadAvatarBundle`, `parseAvatarManifest`, `loadHeadAvatar`, `HeadBundleInput`, `fetchApprovedAvatar`, `createPersonaDriver`, `createSpatialPersonaDriver`, `createExpressionController`, `createBodyV4GazeWriter`, `createHeadSpeechPlayer`, `ExpressionTimeline`, `ExpressionController`, `ExpressionProfile`, `ExpressionRig`, `SpatialFrame` (now `DriverInput`), and the hand-binding `AvatarBinding` (now `HandBinding`, which frees the name). `AvatarManifest` stays exported for tools such as `packages/avatar-gpu` (D7).

## One change from ADR 0001: `Avatar.load`, not `loadAvatar`

ADR 0001 wrote `loadAvatar(source, options)`. The spec uses `Avatar.load(source, options)`:

- A free `loadAvatar` that only calls `Avatar.load` is the JS facade both skills forbid. A free function implemented natively would need a separate root HybridObject.
- `GaussianScene.load` and `GnmRig.load` already use the static-factory form, so one form covers all three loaders.
- The call site reads the same: `await Avatar.load(source, { target: 'androidXR' })`.

## Rule table

Rules from `api-design` (AD) and `build-nitro-modules` (BN) that shaped each export.

| Export | Rules applied |
| --- | --- |
| `Avatar` | AD "async factory resolves a ready object"; BN "HybridObject is the API, no facade"; AD "document ownership and cleanup" |
| `Avatar.createDriver` | AD "encode lifecycle in the object graph": a driver exists only on a loaded avatar |
| `AvatarDriver.update` | AD "sync only for cheap local work": it copies input under one lock, and solving runs on the render thread. BN "do not wrap hot-path values in needless structs": a single `DriverInput` replaces up to six calls |
| `RigBinding` | AD and BN "return configured handles; reconfiguration invalidates them" (F5, F9). AD "capability fields, not dead methods": `availableRegions` |
| `GnmRig.commitFrame` | AD "options object for three or more same-type values"; one lock (F1) |
| `GaussianScene.id` | AD "no irrelevant internals in the public contract": `@internal`, kept only because of D3 |
| `FaceSample.trackedChannels`, `HandSample.orientationValid` | AD "explicit state over hidden sentinels": validity follows OpenXR flags, with no NaN markers |
| `XrHandJoint`, `BundleTarget`, `AvatarProfile` | AD "literal unions over strings or enums" |
| Unit-bearing names | AD "units in names": `maxDistanceM`, `timeSeconds`, `yawRadians`, `verticalFovRadians`, `nearM`, `farM` |
| `getGaussianErrorCode` | AD "real `Error` objects"; Nitro v1 carries only the message, so the code is parsed from it (D5) |
| `src/index.ts` | AD and BN "entry points are barrels only" (F11) |

## Ownership

| Object | Owned by | Released by | Notes |
| --- | --- | --- | --- |
| `Avatar` | App | `avatar.dispose()`, or GC | Releases the driver, binding, rig and scene in that order |
| `GaussianScene`, `GnmRig`, `RigBinding` from an avatar | The `Avatar` | The avatar | Disposing one directly is allowed. The avatar then reports `E_BINDING_STALE` or a released object on its next use |
| `AvatarDriver` | App, created by its `Avatar` | `driver.dispose()` or the avatar | While it exists, `commitFrame` throws `E_RIG_OWNED` |
| Buffers in `RigFrame`, `DriverInput`, `SpeechTrack` | App | n/a | Borrowed for the call and copied once natively. The app may reuse them immediately |
| Partial results of a failed `Avatar.load` | The loader | The loader, before rejecting (F4) | |

## Threading for one driven frame

| Step | Thread | Work |
| --- | --- | --- |
| `driver.update(input)` | JS (or any runtime that holds the HybridObject) | Copies `input` into the driver's pending slot under one lock, then returns |
| Solve | Render thread, once per frame | Samples speech at `timeSeconds`, applies precedence per channel, solves hands through `HandBinding`, then writes the rig under the rig lock |
| Evaluate and draw | Render thread | Unchanged-frame early return still applies |
| `Avatar.load` | Nitro worker thread | Calls `source.read` through Nitro's `Callback`, which hops to JS and back; hashing, budget checks, decoding and binding stay on the worker |

Solving on the render thread keeps per-frame maths off the JS thread (F8). It also means JS sends tracking samples, not solved joints.

## Delivery

Every spec change ships in the same PR as its native implementation and a test that fails first. That keeps `main` buildable without stubs. The spec in this record is the target each slice moves toward.

| Slice | Spec change | Findings |
| --- | --- | --- |
| 1 | `GnmRig.commitFrame`, `RigFrame`, types moved to `types/` | F1 |
| 2 | Error codes, `getGaussianErrorCode`, view `onError(Error)` | F10, D5 |
| 3 | `RigBinding`, `bindToRig` returns it, identity staleness | F9, F5 |
| 4 | `Avatar`, `Avatar.load` with native SHA-256 and caps; JS loaders deleted | F4, F6, F14, D7 to D9 |
| 5 | `AvatarDriver`; JS drivers deleted | F2, F7, F8 |
| 6 | `Camera.up`, `background`, accessibility props | F12, F13 |
| — | View recovery after GPU loss (`E_GPU_LOST`) | F3, D11; no spec change beyond slice 2 |

Slice 4 differs from this record in four ways:

- `serde` and `serde_json` join `sha2` as runtime dependencies of the engine. The owner approved them on 2026-12-30, so that the engine parses `manifest.json` with the types generated from the schema instead of a second, hand-written parser. `generate.mjs` now writes those types, with the schema's enum, length and digest checks, to `crates/gaussian-engine/src/manifest.rs`, and `packages/avatar-bundle/rust` re-exports them.
- `Avatar.createDriver` arrives with `AvatarDriver` in slice 5.
- `Avatar.load` also rejects with `E_FILE_INVALID` (a verified asset that does not decode, disagrees with the manifest or does not bind) and `E_INVALID_ARGUMENT` (a `maxSplatCount` that is not a positive whole number).
- `Avatar.load` reads only the cloud and the rig. The optional `dynamic`, `refresh` and `faceTracks` entries are checked as manifest fields but not read, because nothing consumes them yet.

Slice 5 differs from this record in four ways:

- `AvatarDriver.update` also throws `E_INVALID_ARGUMENT`, naming the field, for input that does not fit the rig, and `E_RELEASED` after `dispose`. Nothing is stored in either case.
- Gaze keeps the limits of the JS writer it replaces: yaw ±0.42 rad and pitch ±0.32 rad.
- Disposing a driver leaves the pose where it was; `reset` returns to neutral. A speech track that has ended contributes zero.
- The example companion and `persona.ts` load a scene and rig without a bundle, so they keep animating through `rig.commitFrame` and have no driver.

The `head-v4` face channel order is the `XR_ANDROID_face_tracking` order. Studio requires a rig's 68 channel names to equal the `OPENXR` list in `sidecar/studio.py`, and that list matches `CanonicalBlendshape` in `crates/gaussian-xr` name for name. So Android XR face weights pass to `FaceSample.weights` unchanged for `head-v4`; `body-v4` still needs `OpenXrToGnmProjection`.

Slice 6 matches this record. `background` is checked natively: each component must be from 0 to 1.

Slice 7 goes beyond this record. On 2026-12-30 the owner chose to generate idle motion natively in the driver, rather than in a JS layer feeding `pose` and `gaze`, so that a persona looks alive with no tracking and per-frame maths stays off the JS thread (F8). It adds `AvatarDriverOptions.idle` (`IdleOptions`, a seed), `DriverInput.conversation` (`ConversationState`) and `DriverInput.lookDirection`. The timings follow a study of a hand-tuned production persona. Idle signals merge by maximum under tracked channels, and idle rotations compose onto the pose of untracked joints. On `body-v4`, facial idle motion needs expression targets named after OpenXR channels, because the 383 GNM channels have no published mapping to them.

Slice 8 goes beyond the record too. On 2026-12-30 the owner chose to hand posed splats to the XR app's own splat pass, rather than build a stereo XR backend into GaussianExpo or keep a second animation path in the app. The scene stays the unit: an export opens on a scene's existing `id`, keeps the scene alive like a view, and solves its driver when it writes. No JavaScript API is added. Engine symbols stay private to the shared library; one exported function, `gaussianexpo_splat_api`, returns a versioned table, so the consumer finds it with `dlsym` and GaussianExpo stays optional. Scale is exported linear, matching `GaussianSplat`.

## Consequences

- Easier: one loader, one writer, and errors an app can switch on.
- Harder: the driver needs calibration (`HandBinding`, `ExpressionTarget`) passed in at creation, so the example app must load it from the bundle or ship it.
- Checked in slice 5: OpenXR face channel order for `head-v4` (see above).

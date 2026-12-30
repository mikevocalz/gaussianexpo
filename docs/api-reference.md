# API reference

Everything below is exported from the package root. CI fails if an export lacks JSDoc or an entry on this page.

~~~ts
import {
  Avatar, GaussianScene, GaussianView, GnmRig, getGaussianErrorCode,
  type AvatarDriver, type AvatarDriverOptions, type DriverInput, type Camera,
} from 'gaussianexpo';
~~~

## Avatar

A verified persona from one [Avatar Bundle v1](AVATAR_BUNDLE.md): a scene, its rig and their binding. Dispose it when the screen goes away. A pending load cannot be cancelled.

### Avatar.load(source, options)

Returns `Promise<Avatar>`. Reads, hashes (SHA-256), budgets, decodes and binds the bundle natively. A failed load releases everything it created before rejecting with `E_MANIFEST_INVALID`, `E_ASSET_READ`, `E_HASH_MISMATCH`, `E_CLOUD_TOO_LARGE`, `E_PROFILE_UNSUPPORTED`, `E_FILE_INVALID` or `E_INVALID_ARGUMENT`.

| Type | Members |
| --- | --- |
| `BundleSource` | `manifest: string` is `manifest.json` as UTF-8. `read(path, expectedBytes)` resolves with the asset at a manifest-relative path, such as `splats.ply`, and must deliver exactly `expectedBytes` bytes |
| `LoadAvatarOptions` | `target: BundleTarget`. `maxSplatCount?: number` rejects larger clouds with `E_CLOUD_TOO_LARGE`; above the target's cap it is clamped to the cap |
| `BundleTarget` | `'visionOS27'` (150,000 splats), `'androidXR'` (300,000) or `'standalone'` (400,000) |
| `AvatarManifest` | The generated type of `manifest.json`, for apps that build or inspect bundles. Field rules are in [Avatar Bundle v1](AVATAR_BUNDLE.md) |

### Members

| Member | Meaning |
| --- | --- |
| `profile: AvatarProfile` | `'head-v4'` (68 expressions, 4 joints) or `'body-v4'` (383 expressions, 64 joints), derived from the rig |
| `scene: GaussianScene` | Pass to `GaussianView` |
| `rig: GnmRig` | The rig. While a driver exists, only the driver writes to it |
| `binding: RigBinding` | Fit distance and region opacity |
| `createDriver(options)` | Returns the rig's one `AvatarDriver`. Throws `E_RIG_OWNED` if one exists, or `E_INVALID_ARGUMENT` for options that do not fit the rig |
| `dispose()` | Releases the driver, binding, rig and scene |

## AvatarDriver

The one native writer of an avatar's rig. `update(input)` copies a `DriverInput` and returns without waiting; the render thread solves it. `reset()` returns to neutral and forgets the last time, for example after a seek. `dispose()` gives `GnmRig.commitFrame` back to the app. Precedence and idle motion are explained in [Driving an avatar](spatial-persona.md).

`update` throws `E_TIME_REWOUND` if `timeSeconds` is lower than the previous call's, and `E_INVALID_ARGUMENT` for an input that does not fit the rig, including a `timeSeconds` above 604,800 (one week).

### AvatarDriverOptions

Copied once at creation.

| Field | Type | Meaning |
| --- | --- | --- |
| `speechTrack?` | `SpeechTrack` | `frames`: `expressionCount` float32 coefficients per frame, back to back. `framesPerSecond`: positive |
| `handBindings?` | `HandBinding[]` | Each maps a tracked `source` joint, relative to a `parent` joint, onto a rig `joint`, for one `side` (`HandSide`: `'left'` or `'right'`), with `rest` and `basis` quaternions from the model's calibration. Joints are `XrHandJoint` names in OpenXR order, from `'palm'` and `'wrist'` to `'little-tip'` |
| `expressionTargets?` | `ExpressionTarget[]` | Each has a unique `name` and a `delta` of `expressionCount` float32 values from neutral |
| `idle?` | `IdleOptions` | `seed?: number` (default 1). Turns on the driver's own blinks, gaze, breathing, smiles and gestures |

### DriverInput

An omitted input means "not tracked now", not "keep the last value".

| Field | Type | Meaning |
| --- | --- | --- |
| `timeSeconds` | `number` | Seconds on the speech clock, from 0 to 604,800. Must not decrease until `reset` |
| `face?` | `FaceSample` | `weights`: `expressionCount` float32 values. `trackedChannels?`: one byte per channel, non-zero when tracked; default all tracked |
| `gaze?` | `GazeSample` | `left?` and `right?` `EyeDirection`s, each with `yawRadians` (positive turns +Z toward +X) and `pitchRadians` (positive looks up) |
| `hands?` | `HandsSample` | `left?` and `right?` `HandSample`s: `orientations`, 26 float32 quaternions in `XrHandJoint` order, and `orientationValid`, one byte per joint |
| `pose?` | `PoseSample` | `rotations?`: an axis-angle triplet per joint in radians. `translation?`: root position in metres. `expressionWeights?`: one weight from 0 to 1 per expression target |
| `conversation?` | `ConversationState` | `'listening'`, `'speaking'` or `'thinking'`; shapes idle motion. Default: speaking near voiced speech-track frames, otherwise listening |
| `lookDirection?` | `EyeDirection` | Where idle gaze rests, such as toward the other person in a call. Default straight ahead |

## GaussianScene

A decoded Gaussian cloud, optionally attached to a GNM rig.

### GaussianScene.load(data, options?)

Returns Promise<GaussianScene>. data is the complete file as an ArrayBuffer.

`LoadOptions`:
- `format?: SplatFormat`: `'ply'`, `'spz'` or `'splat'`. PLY and SPZ are detected; headerless `.splat` must be named.
- `upAxis?: UpAxis`: `'y-down'` or `'y-up'`. Defaults to y-down for PLY and `.splat`; SPZ stores its own axis.

### Read-only properties

| Property | Meaning |
| --- | --- |
| id: number | Native scene registry identifier used by the view |
| splatCount: number | Number of valid decoded splats |
| skippedCount: number | Number skipped for invalid/degenerate values |
| shDegree: number | Spherical-harmonic degree, 0–3 |
| min: Vector3 | Minimum decoded splat-center bounds |
| max: Vector3 | Maximum decoded splat-center bounds |

`Vector3` is `{ x, y, z }` in metres: +X right, +Y up, +Z toward the viewer.

### scene.bindToRig(rig, alignment?)

Returns Promise<RigBinding>. It binds in the rig's current identity and rest pose. If binds of one scene overlap, the last one called is attached, even if an earlier one finishes later. The others resolve to bindings that are already stale.

`Alignment` has `scale: number`, `rotation: Quaternion` (a unit `{ x, y, z, w }`) and `translation: Vector3` in metres. Transform order is scale, rotation, translation.

## RigBinding

A scene attached to a rig's surface.

| Member | Meaning |
| --- | --- |
| maxDistanceM: number | Largest distance in metres from a splat to the rig surface. A large value usually means a wrong alignment |
| availableRegions: PersonaRegion[] | Regions this rig can fade, from `PersonaRegion`: `'bust'`, `'left-hand'` and `'right-hand'`. A head-only rig has only `'bust'` |
| isStale: boolean | True once a newer bind replaced this one, or the rig's identity changed. Bind again |
| setRegionOpacity(region, opacity) | Fades a region. Opacity is clamped to 0..1; non-finite becomes zero. Throws `E_REGION_UNAVAILABLE` for a region not in availableRegions and `E_BINDING_STALE` when isStale is true |

## GnmRig

A GNM Head v4 or Body v4 model and its current parameters. While an `AvatarDriver` exists, `commitFrame` throws `E_RIG_OWNED`.

### GnmRig.load(data)

Returns Promise<GnmRig> from a .gnmpack ArrayBuffer.

### Read-only properties

| Property | Meaning |
| --- | --- |
| identityCount: number | Identity coefficient count; zero when baked |
| expressionCount: number | Expression coefficient count |
| jointNames: string[] | Control joint names in rotation order |

### Parameters

`setIdentity(buffer)` and `commitFrame(frame)` (a `RigFrame`) take ArrayBuffers of 32-bit floats, validate their length and values, and copy them before returning. `commitFrame` stores every field you pass under one lock, so the renderer never draws half of a frame. Fields you leave out keep their last value. If any field is invalid, it throws and stores nothing.

| Call | Required values | Units / order |
| --- | --- | --- |
| setIdentity(buffer) | identityCount floats | GNM identity coefficient order |
| commitFrame({ expression }) | expressionCount floats | GNM expression coefficient order |
| commitFrame({ rotations }) | jointNames.length * 3 floats | Bone-aligned axis-angle triplet per joint, radians |
| commitFrame({ translation }) | Vector3 | Root offset in metres |

Use new Float32Array(count) and pass its .buffer. For joint index i, rotation begins at i * 3. Model names and parameter order are authoritative.

## GaussianView

A native React component that draws the scene with the platform GPU backend. The area behind splats is transparent unless `background` is set.

`GaussianViewProps` accepts React Native `style`, `testID` and every accessibility prop (`accessibilityLabel`, `accessibilityRole`, `accessible`, `role`, `aria-*` and the rest). Screen readers cannot see the splats, so give the view an `accessibilityLabel` that names the persona. It adds:

| Prop | Type | Meaning |
| --- | --- | --- |
| scene? | GaussianScene | Scene to draw; omit to show an empty view |
| camera? | Camera | Perspective camera; omitted means automatic front framing |
| background? | `Color` | Straight-alpha `red`, `green`, `blue` and `alpha`, each from 0 to 1; omitted means transparent. Out of range reports `E_INVALID_ARGUMENT` through onError |
| onReady? | () => void | Called after the first frame of each scene |
| onError? | (error: Error) => void | Scene, camera or GPU error. Read the cause with getGaussianErrorCode(error) |

### Camera

The exported `Camera` type has `position` and `target` vectors, an optional `up` vector (default +Y), `verticalFovRadians`, and `nearM` and `farM` clip distances in metres.

Coordinates: +X right, +Y up and +Z toward the viewer. `verticalFovRadians` must be between 0 and π; `nearM` must be positive and `farM` greater than `nearM`. Position and target must describe a valid view direction, and `up` must not point along it.

~~~ts
const camera: Camera = {
  position: { x: 0, y: 1.45, z: 2.2 },
  target: { x: 0, y: 1.38, z: 0 },
  verticalFovRadians: 0.8,
  nearM: 0.05,
  farM: 10,
};
~~~

## Errors and operational guidance

- Scene loading, rig loading and binding are asynchronous. Catch their rejections. Parameter setters are synchronous and can throw on invalid input.
- Every native error message starts with a stable code in brackets, such as `[E_FILE_INVALID] truncated file`. Nitro may put the method name in front of it. `getGaussianErrorCode(error)` returns that code as a `GaussianErrorCode`, or `undefined` for anything else.

| Code | Meaning |
| --- | --- |
| E_INVALID_ARGUMENT | A value was the wrong length, out of range or not finite |
| E_FILE_INVALID | A splat or rig file could not be decoded |
| E_RELEASED | The scene, rig or driver was already released |
| E_GPU_LOST | The GPU could not be opened or stopped working. The view stays blank |
| E_INTERNAL | The engine hit a bug. Report the message |
| E_BINDING_STALE | A newer bind replaced the binding, or the rig's identity changed. Bind again |
| E_REGION_UNAVAILABLE | The bound rig has no such region |
| E_MANIFEST_INVALID | A bundle's `manifest.json` is not valid Avatar Bundle v1 |
| E_ASSET_READ | `BundleSource.read` rejected or delivered the wrong length |
| E_HASH_MISMATCH | An asset's SHA-256 differs from the manifest |
| E_CLOUD_TOO_LARGE | The cloud has more splats than the target allows |
| E_PROFILE_UNSUPPORTED | The rig is neither Head v4 nor Body v4 |
| E_RIG_OWNED | An `AvatarDriver` owns the rig |
| E_TIME_REWOUND | `DriverInput.timeSeconds` went backwards without `reset` |

- Native rendering errors are reported through onError. If a scene exceeds the device’s buffer limit, the view keeps its last accepted scene; select a smaller scene without remounting. If the GPU fails, the view opens a new surface once and carries on. If that fails too, onError receives `E_GPU_LOST` once and the view stays blank until you set a different scene or remount it.
- Successful decode does not guarantee the cloud is correctly oriented or aligned to a rig.
- The engine caps decoded cloud memory at 512 MiB; large assets may be rejected or exceed device GPU limits.

# API reference

Public exports are available from the package root:

~~~ts
import {
  GaussianScene, GaussianView, GnmRig,
  type GaussianViewProps, type Alignment, type Camera, type LoadOptions,
  type PersonaRegion, type Quaternion, type SplatFormat, type UpAxis, type Vector3,
} from 'gaussianexpo';
~~~

## GaussianScene

A decoded Gaussian cloud, optionally attached to a GNM rig.

### GaussianScene.load(data, options?)

Returns Promise<GaussianScene>. data is the complete file as an ArrayBuffer.

LoadOptions:
- format?: 'ply' | 'spz' | 'splat'. PLY/SPZ can be detected; headerless .splat must be named.
- upAxis?: 'y-down' | 'y-up'. Defaults to y-down for PLY and .splat; SPZ stores its own axis.

### Read-only properties

| Property | Meaning |
| --- | --- |
| id: number | Native scene registry identifier used by the view |
| splatCount: number | Number of valid decoded splats |
| skippedCount: number | Number skipped for invalid/degenerate values |
| shDegree: number | Spherical-harmonic degree, 0–3 |
| min: Vector3 | Minimum decoded splat-center bounds |
| max: Vector3 | Maximum decoded splat-center bounds |

Vector3 is { x: number; y: number; z: number }.

### scene.bindToRig(rig, alignment?)

Returns Promise<RigBinding>. It binds in the rig's current identity and rest pose. If binds of one scene overlap, the last one called is attached, even if an earlier one finishes later. The others resolve to bindings that are already stale.

Alignment has scale: number, rotation: Quaternion ({ x, y, z, w }), and translation: Vector3 in metres. Transform order is scale, rotation, translation.

## RigBinding

A scene attached to a rig's surface.

| Member | Meaning |
| --- | --- |
| maxDistanceM: number | Largest distance in metres from a splat to the rig surface. A large value usually means a wrong alignment |
| availableRegions: PersonaRegion[] | Regions this rig can fade. A head-only rig has only 'bust' |
| isStale: boolean | True once a newer bind replaced this one, or the rig's identity changed. Bind again |
| setRegionOpacity(region, opacity) | Fades a region. Opacity is clamped to 0..1; non-finite becomes zero. Throws `E_REGION_UNAVAILABLE` for a region not in availableRegions and `E_BINDING_STALE` when isStale is true |

## GnmRig

A GNM Body v4 model and its current parameters.

### GnmRig.load(data)

Returns Promise<GnmRig> from a .gnmpack ArrayBuffer.

### Read-only properties

| Property | Meaning |
| --- | --- |
| identityCount: number | Identity coefficient count; zero when baked |
| expressionCount: number | Expression coefficient count |
| jointNames: string[] | Control joint names in rotation order |

### Parameters

`setIdentity(buffer)` and `commitFrame(frame)` take ArrayBuffers of 32-bit floats, validate their length and values, and copy them before returning. `commitFrame` stores every field you pass under one lock, so the renderer never draws half of a frame. Fields you leave out keep their last value. If any field is invalid, it throws and stores nothing.

| Call | Required values | Units / order |
| --- | --- | --- |
| setIdentity(buffer) | identityCount floats | GNM identity coefficient order |
| commitFrame({ expression }) | expressionCount floats | GNM expression coefficient order |
| commitFrame({ rotations }) | jointNames.length * 3 floats | Bone-aligned axis-angle triplet per joint, radians |
| commitFrame({ translation }) | Vector3 | Root offset in metres |

Use new Float32Array(count) and pass its .buffer. For joint index i, rotation begins at i * 3. Model names and parameter order are authoritative.

## GaussianView

A native React component that draws the scene with the platform GPU backend. The area behind splats is transparent unless `background` is set.

GaussianViewProps accepts React Native `style`, `testID` and every accessibility prop (`accessibilityLabel`, `accessibilityRole`, `accessible`, `role`, `aria-*` and the rest). Screen readers cannot see the splats, so give the view an `accessibilityLabel` that names the persona. It adds:

| Prop | Type | Meaning |
| --- | --- | --- |
| scene? | GaussianScene | Scene to draw; omit to show an empty view |
| camera? | Camera | Perspective camera; omitted means automatic front framing |
| background? | Color | Straight-alpha `red`, `green`, `blue` and `alpha`, each from 0 to 1; omitted means transparent. Out of range reports `E_INVALID_ARGUMENT` through onError |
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
- Every native error message starts with a stable code in brackets, such as `[E_FILE_INVALID] truncated file`. Nitro may put the method name in front of it. `getGaussianErrorCode(error)` finds the code and returns `undefined` for anything else.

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

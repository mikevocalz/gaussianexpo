# Driving an avatar

`avatar.createDriver(options)` returns the avatar's single native writer, an `AvatarDriver`. Each frame, pass it everything known at that instant. The engine solves the frame on the render thread, so JS sends samples, not solved joints.

```ts
import { Avatar, type DriverInput } from 'gaussianexpo'

const avatar = await Avatar.load(source, { target: 'android-xr' })
const driver = avatar.createDriver({
  speechTrack: { frames: speechBytes, framesPerSecond: 30 },
  handBindings,       // body-v4 only, from the model's calibration
  expressionTargets,  // named deltas that pose.expressionWeights blends
})

// On each playback tick, on the same clock as the voice
driver.update({
  timeSeconds: context.currentTime - start,
  face: tracking ? { weights: faceBytes, trackedChannels } : undefined,
  gaze: { left: { yawRadians, pitchRadians }, right: { yawRadians, pitchRadians } },
  hands: { left: hands.left, right: hands.right },
  pose: { rotations: jointAxisAngles, expressionWeights },
} satisfies DriverInput)

driver.reset()   // after a seek: neutral, and time may start again from zero
driver.dispose() // gives rig.commitFrame back to the app
```

## Precedence

An omitted input means "not tracked now". The driver never keeps a previous frame's value.

| Channel | Source, in order |
| --- | --- |
| Each expression channel | Tracked face channel, then the speech frame at `timeSeconds`, then zero. Then `pose.expressionWeights` times each `expressionTargets[k].delta` is added. |
| Each eye | `gaze`, then `pose.rotations`, then rest. Yaw is clamped to ±0.42 rad and pitch to ±0.32 rad. |
| Each joint in `handBindings` | The tracked hand, when both its source and parent joints are valid, then `pose.rotations`, then rest. |
| Every other joint, and the root | `pose.rotations` and `pose.translation`, then rest. |

A tracked zero wins over speech. Untracked channels follow `face.trackedChannels`, one byte per channel; by default every channel is tracked. A speech track that has ended contributes zero.

## Inputs

- `timeSeconds` must not go backwards until `reset`. A lower value throws `E_TIME_REWOUND`.
- Buffers are float32 in rig order: `face.weights` and each speech frame have `rig.expressionCount` values, and `pose.rotations` has three bone-aligned axis-angle radians per joint in `rig.jointNames` order.
- Gaze is avatar-local radians. Positive yaw turns +Z toward +X, and positive pitch looks up. Gaze needs `left_eye` and `right_eye` joints.
- Hands hold 26 quaternions (x, y, z, w) in `XrHandJoint` order, as OpenXR hand tracking reports them, and one validity byte per joint.
- Each hand binding names a rig joint, a side, and the tracked `source` and `parent` joints, for example `index-intermediate` and `index-proximal`. In a neutral capture, `rest = inverse(parent) × source`. `basis` is the rotation from GNM bone axes into neutral source axes. Do not assume identity axes across runtimes.
- Every buffer is copied during the call, so the app may reuse it straight away.

For `head-v4`, the 68 channels are in `XR_ANDROID_face_tracking` order, so Android XR face weights pass to `face.weights` unchanged. For `body-v4`, project them to 383 channels with `OpenXrToGnmProjection` first.

Anything malformed throws `E_INVALID_ARGUMENT`, naming the field, and changes nothing.

## Ownership

While a driver exists, `rig.commitFrame` and a second `createDriver` throw `E_RIG_OWNED`. Disposing the avatar disposes its driver first. Disposing the driver leaves the pose where the driver left it.

The driver consumes the samples it is given. It does not read sensors, infer visemes from audio or animate on its own; an app that wants idle motion with no tracking supplies it through `pose` and `gaze`.

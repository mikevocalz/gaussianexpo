# Driving an avatar

`avatar.createDriver(options)` returns the avatar's single native writer, an `AvatarDriver`. Each frame, pass it everything known at that instant. The engine solves the frame on the render thread, so JS sends samples, not solved joints.

```ts
import { Avatar, type DriverInput } from 'gaussianexpo'

const avatar = await Avatar.load(source, { target: 'android-xr' })
const driver = avatar.createDriver({
  speechTrack: { frames: speechBytes, framesPerSecond: 30 },
  handBindings,       // body-v4 only, from the model's calibration
  expressionTargets,  // named deltas that pose.expressionWeights blends
  idle: { seed: 7 },  // natural motion for whatever nothing else drives
})

// On each playback tick, on the same clock as the voice
driver.update({
  timeSeconds: context.currentTime - start,
  face: tracking ? { weights: faceBytes, trackedChannels } : undefined,
  gaze: { left: { yawRadians, pitchRadians }, right: { yawRadians, pitchRadians } },
  hands: { left: hands.left, right: hands.right },
  pose: { rotations: jointAxisAngles, expressionWeights },
  conversation: 'listening',                    // or 'speaking' / 'thinking'
  lookDirection: { yawRadians, pitchRadians },  // toward the other person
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

With `idle` on, idle motion sits under everything above. Idle facial signals merge by maximum into channels that are not tracked, and idle rotations compose onto the pose of every joint that tracking does not drive. Tracked gaze replaces idle eye motion for that eye, and a tracked hand replaces idle motion on the finger joints it drives.

## Idle motion

`idle: { seed }` makes the driver move the persona when nothing tracks it, sampled at `timeSeconds` on the render thread:

| Motion | Behaviour |
| --- | --- |
| Blinks | About 15 to 20 a minute while listening: 0.12 s closing and 0.18 s opening, sometimes doubled, more often in pauses while speaking and right after a saccade |
| Saccades | Every 0.3 to 2 s, within ±2° of the look direction (±0.8° while speaking) |
| Gaze breaks | A glance 4 to 8° aside every 3 to 4 s, so eye contact never lasts much past 3 s |
| Head | Follows the eyes at 35% with a 0.35 s lag, plus a slow drift of up to 0.3° |
| Breathing and sway | A breath every 3.7 to 5 s lifts the root 1.8 mm and tips the neck 0.3°; the body sways up to 15 mm |
| Face | A resting smile that drifts, a fuller smile every 8 to 24 s, lips parting every 6 to 19 s, eyes widening just before speech starts |
| Gestures | While speaking, a beat of the forearm and wrist after each onset that follows at least 0.28 s of quiet, then a rest of at least 2 s |
| Arms, wrists and fingers | Small slow movement of the upper arms, wrists and finger phalanges |

`conversation` shapes it. When omitted, the driver counts as `speaking` within 0.5 s of voiced speech-track frames and `listening` otherwise. `thinking` turns the gaze about 2.5° aside and 1.2° down. `lookDirection` sets where gaze rests: point it at the other person in a call.

On `head-v4`, facial signals drive the OpenXR channels directly, such as `eyes_closed_l` and `lip_corner_puller_l`. On `body-v4`, they drive the `expressionTargets` named after those channels, and do nothing when no such target exists. Joints are found by name (`head`, `neck`, `left_eye`, `left_arm`, `left_elbow`, `left_hand`, and phalanges such as `left_hand_index_2`), and any the rig lacks are skipped. The same seed and inputs give the same motion; give each persona its own seed. `reset` starts the motion again from the seed.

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

The driver does not read sensors or infer visemes from audio. Without `idle`, it adds no motion of its own.

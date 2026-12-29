# Spatial persona input

Use one driver per bound GnmRig. Pass the model's finger bindings and a speech timeline sampled in calibrated GNM order. On each playback tick, read the latest Viro onHandUpdate nativeEvent.

```ts
const driver = createSpatialPersonaDriver(rig, bindings, speech)
driver.frame({ seconds: playbackSeconds, left: hands.left, right: hands.right,
  pose: bodyPose, gaze, face: trackedChannels })
```

Supply bodyPose in bone-local radians, including wrists and head. Gaze is head-local radians. Face is a rig-sized array where undefined leaves the corresponding speech channel alone and zero explicitly overrides it. Use a monotonic audio clock and reset on seeks. Missing hands use the supplied pose or neutral. Keep the scene node's drag transform separate from the skeletal pose.

Each finger binding names a GNM joint from rig.jointNames, side, Viro source and parent keys (e.g. indexIntermediate and indexProximal). In a neutral capture, rest = inverse(parent) × source. Set basis to the rotation taking GNM bone coordinates into neutral source coordinates. Quaternions use xyzw. Do not assume identity axes across runtimes. Android scene rotations require mikevocalz/viro#104.

This adapter consumes supplied tracking and speech. It does not capture sensors, generate visemes or register a Viro renderer. Run node --test tests/spatialPersona.test.mjs on Node 24.

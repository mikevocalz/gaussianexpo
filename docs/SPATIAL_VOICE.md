# Spatial voice and expression detail

`@gaussianexpo/avatar-audio` is not on npm yet. Pack it with `npm pack --workspace @gaussianexpo/avatar-audio`
from this repository and install the tarball in the host app, together with react-native-audio-api 1.0.3.
Follow the [native installation guide](https://docs.swmansion.com/react-native-audio-api/)
and rebuild. The renderer has no audio dependency. `npm test` at the repository root runs this package's tests.

Use a dedicated mono source with no existing connection to the destination.
Pass world-space metres, right-handed, Y up, forward along negative Z.
Use the same anchor transform for the mouth and camera. Supply orthonormal
listener forward and up vectors from the host. Share a single context and listener.

```ts
import { AudioContext } from 'react-native-audio-api'
import { attachMouth, setListener } from '@gaussianexpo/avatar-audio'

const ctx = new AudioContext()
const voice = ctx.createBufferSource()
voice.buffer = await ctx.decodeAudioData(voiceBytes)
setListener(ctx, [0, 1.6, 0], [0, 0, -1], [0, 1, 0])
const output = attachMouth(voice, [0, 1.55, -1.2])
voice.start()
output.move(0.4, 1.55, -1.2)
// On teardown call output.dispose() and release the source and context.
```

For headphones select attachHeadphones(voice, responses) instead of attachMouth.
Call output.aim(listenerRelativeDegrees, gain) on pose events. Zero is front,
90 right, 180 back and 270 left. Provide 4–16 evenly spaced stereo impulse
responses at the context sample rate with consistent levels and time origins.
This fixed horizontal convolution bank uses two adjacent mix gains per direction.
All convolvers stay connected. Measure CPU cost before selecting a bank size.
Avoid double spatialization on operating systems applying a second headphone effect.
The equal-power panner path provides distance and left/right cues. The headphone
path needs the host to supply distance gain, relative azimuth.
Neither path acquires tracking permission or starts recording.

## Native expression mixing

After permission, confidence and tracking-loss policy, call
OpenXrToGnmProjection::project_into with reusable output storage and an optional
same-basis additive PCA detail vector. Pass None on tracking-only frames.
On rejection apply the host's tracking-loss policy. A neutral frame with a
full detail vector also supports direct coefficient playback. The existing
Nitro GnmRig.commitFrame accepts the resulting 383 float32 values as
`expression`, an exact 1532-byte ArrayBuffer for Body v4. Never pass a raw 68-value frame to a Body v4 rig.
An `AvatarDriver` speech track holds `rig.expressionCount` floats per frame: 68 for a Studio Head v4 rig, 383 for Body v4.
The projection still has at most 68 independent tracking dimensions. Validate
the projection against the loaded rig's basis and coefficient ordering.
A matching length alone cannot establish HEAD/BODY compatibility.

The Rust mixer is a callable library, with no live XR-to-Nitro scheduler yet.
The tests use synthetic rows to exercise every detail slot and fallback parity.
No model, raw face, voice recording is shipped.

TODO(EXTERNAL) Supply a verified Body v4 projection with basis digest, a calibrated
383-float residual source with timing and neutral samples. For personal tuning use calibrated stereo
head responses at the device rate. Check front/back localization, pose latency,
audio underruns and render frame times on physical Android XR and Vision Pro.

## Headphone playback with a prerecorded expression track

The optional kemar.ts module contains eight horizontal responses from Bill Gardner
and Keith Martin, MIT Media Lab Machine Listening Group, MIT KEMAR normal pinna.
Copyright 1994 MIT Media Laboratory. Free use with citation of the authors for
research or commercial applications. The source was the local libmysofa distribution.
Decode once per context. This is a generic head profile and has no elevation channel.

```ts
import { attachHeadphones } from '@gaussianexpo/avatar-audio'
import { decodeKemar } from '@gaussianexpo/avatar-audio/kemar'

const ring = attachHeadphones(voice, await decodeKemar(ctx))
const at = ctx.currentTime + 0.1
const driver = avatar.createDriver({ speechTrack: { frames, framesPerSecond: 24 } })
voice.start(at)
function draw() {
  const timeSeconds = ctx.currentTime - at
  if (timeSeconds >= 0) driver.update({ timeSeconds })
  requestAnimationFrame(draw)
}
draw()
// On pose events call ring.aim(azimuthDegrees, gain).
// On cancellation call driver.dispose() and ring.dispose(), then stop the voice.
```

`frames` is one contiguous float32 buffer in rig order, copied once when the
driver is created. The engine picks the frame for `timeSeconds`, so frames
missed during a stall are skipped. After the last frame the face returns to neutral.
There is no audio-to-viseme inference. Align the recording and track at source.

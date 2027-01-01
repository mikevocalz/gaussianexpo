# Colocated voice and expressive Head v4 playback

React Native Audio API 1.0.3 owns the audio graph. Viro supplies shared positions.
Use one context per room and one dedicated, unconnected mono source per remote
participant. Map authenticated media identities to Viro peer IDs explicitly.
Never connect the same track to the destination or another audio renderer.
If the media SDK only exposes a mixed speaker output, separate PCM sources are
required before positioning individual voices. Mute any duplicate direct playout.

Use Viro's useViroColocation peer snapshots. Publish head poses in the shared
location frame. Convert each remote point with Viro's locationToWorld using
the current location-to-world transform. The listener uses the local headset
world position, unit forward and up from the camera in metres, Y up and -Z forward.
Do not subtract the listener twice. Feed the avatar and the voice the same pose.

```ts
import { attachColocatedVoice, setListener } from '@gaussianexpo/avatar-audio'

// Create once per remote voice. anchor.current is null until locally aligned.
const route = attachColocatedVoice(source, remotePeerId, myPeerId,
  point => anchor.current ? locationToWorld(anchor.current, point) : null)
const face = avatar.createDriver({ speechTrack: { frames: trackBytes, framesPerSecond: 30 } })
const start = context.currentTime + 0.1
source.start(start) // prerecorded example only
// On peer snapshot or anchor change, including local tracking loss
route.update(peers)
// On headset pose updates, once for the shared context
setListener(context, cameraPosition, cameraForward, cameraUp)
// On a playback tick
if (context.currentTime >= start) face.update({ timeSeconds: context.currentTime - start })
// On teardown
route.dispose()
face.dispose()
```

Use an empty snapshot on room disconnection or stale tracking. Dispose when a
peer leaves. Recreate the route if its media source changes. Never compare sender
timestamps across devices. Movement uses the existing smoothed equal-power panner
and inverse distance attenuation. This path has lateral cues, not measured HRTFs.
For separate physical rooms, use the avatar's placed world position with attachMouth
unless both clients have a common virtual frame.

## Optional NVIDIA speech bake

TODO(EXTERNAL) Supply a local NVIDIA GPU host running an ACE A2FControllerService
with Audio2Face-3D and Audio2Emotion enabled, emitting named ARKit channels and
emotion_aggregate.a2e_output. Use a trusted loopback port or authenticated tunnel.
This is offline inference. No model or service key ships with the app.
Get the nvidia_ace-1.2.0-py3-none-any.whl protocol wheel from
[NVIDIA's samples](https://github.com/NVIDIA/Audio2Face-3D-Samples/tree/main/proto/sample_wheel).
Tested wheel SHA-256 is 0c36066322406cc4670d6140796650e7020ddb20dee380c6a85222390b3a90a4.
Keep this Python 3.12 environment separate from the GNM fitter. Install FFmpeg.

```sh
python3.12 -m venv .ace
. .ace/bin/activate
python -m pip install grpcio==1.86.1 /path/to/nvidia_ace-1.2.0-py3-none-any.whl
python sidecar/ace/bake.py input.wav private-output --port 52000 --strength 0.6
```

Use a fresh output directory per utterance. The sidecar converts WAV to 16 kHz
mono PCM for inference, retains the original WAV, and exports speech-68.f32
(30 Hz little-endian float32, 68 values per frame) plus performance.json with
checksums and emotion timecodes. The ACE controller applies inferred emotion
before mapping. Do not sum raw emotion values into facial weights a second time.
The semantic mapping approximates 44 named controls, leaves unsupported channels
neutral and reserves eye direction for separate tracking. It is not a calibrated
383-channel Body conversion. The player writes absolute face weights. Stop it
when tracking takes ownership. Never run simultaneous facial writers on a rig.

Run python -m unittest sidecar.tests.test_ace and `npm run test:js` at the repository root. The protocol test needs the optional wheel.
TODO(EXTERNAL) Verify generated performances against voiced captures on the GPU
host and pan direction, latency and localization recovery on two physical headsets.

## Live faces over HTTP

`sidecar/ace/serve.py` puts the same controller behind `POST /v1/face`, the
contract moyolearn's ADR-112 defines, so Natalie and the personas share one
host. It returns named ARKit frames and the emotion heard, and keeps no audio.

```sh
AUDIO2FACE_TOKEN=... python sidecar/ace/serve.py --host 0.0.0.0 --port 8011 --ace 127.0.0.1:52000
```

Put TLS in front of it. The Audio2Emotion licence limits that model to use with
Audio2Face and forbids it for recognising people's emotions: send only voices
that drive their own avatar.
TODO(EXTERNAL) Check `preferred_emotion_strength` and latency against a running
controller; the message fields were not exercised without NVIDIA's wheel.

## Mixed-device group calls

Use createVoiceRoom instead of attachColocatedVoice for a call that must
stay audible without localization. The media service (for example Fishjam)
controls membership, authentication and voice transport. Keep its room ID
independent of the physical location. Bind a Viro peer only after verifying
its media identity and shared frame. Never route by display name.

```ts
const room = createVoiceRoom(context, myMediaId,
  p => anchor.current ? locationToWorld(anchor.current, p) : null)
room.join(mediaId, monoSource, avatarSeatWorldMetres, verifiedViroPeerId)
room.update(peers) // complete snapshot, also on anchor changes
room.update([]) // tracking lost, everyone stays audible at their avatar seat
room.leave(mediaId) // track removed, muted or authorization revoked
room.dispose() // end of call
```

For peers without a shared location omit the fourth argument. Each listener
supplies seats in its own world space. Keep calling setListener with its
headset pose. Replace a source or mapping with leave then join. Do not use a
missing Viro peer as evidence a media participant has left. A media disconnect
must tear down its routes, even if Viro still reports poses.

For a shared physical location on supported phones, Vision Pro and Quest,
use ViroReact 3.6+ vpsLocationFrameSource with the same location ID and
vps:<locationId> key. Do not mix unrelated platform anchors. Check support
and paid-plan requirements in https://viro-community.readme.io/docs/co-location.
The host supplies join credentials, per-peer PCM and Viro pose updates.

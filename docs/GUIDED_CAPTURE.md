# Guided avatar capture

This developer workflow uses two native apps and one private, single-user Studio process. The GaussianExpo example keeps the library's exact Nitro v1 nightly. The camera companion pins VisionCamera 5.2.5, Nitro Image 0.15.2 and Nitro Modules 0.37.2 separately. Their published native bindings use HybridObjectRegistry.hpp, absent from this v1 build. Keep separate installs and binaries until a compatible port passes both native builds.

## Run a private session

1. Prepare the local environment in [Head capture](HEAD_CAPTURE.md) and [Avatar Studio](AVATAR_STUDIO.md). Install Python mediapipe with Tasks, Pillow, NumPy, FFprobe and FFmpeg with the flite filter for optional spoken cues. Use a private empty working directory for each run.
2. From the repository root, run the following in a private terminal. Keep the token out of logs, shell history and source control. Use a fresh token for each user.

```sh
export STUDIO_TOKEN="$(openssl rand -hex 32)"
python sidecar/guided_server.py --models /private/models --task /private/face_landmarker.task --output /private/approved
```

3. Put a trusted private HTTPS origin in front of 127.0.0.1 port 8765. Forward Authorization and Content-Length, allow raw PUT up to 512 MiB, disable redirects, caching and recording of headers or bodies. Keep it off the public internet. The server assumes a single trusted client pair. Anyone with the token can review, delete or approve.
4. Run npm ci and npm run build at the root. In capture and example separately run npm ci and build native apps using npm run ios or npm run android with the respective toolchains and the repository's native library prerequisites. Use separate Metro ports if running both dev servers. Pair each with the same HTTPS origin and token.
5. In Avatar Capture, use even light, a fixed camera at eye level and help for the rear and crown. Keep hair, clothing and lighting consistent. Follow the eight views and twelve timed prompts in [plan.json](../capture/src/guided/plan.json). Use headphones for directional cues. React Native Audio API uses equal-power panning relative to the listener. There is no headset pose tracking. In-app recording is silent. Imported video may contain sound, so remove private audio before uploading.
6. Review all files before sending. Photos are limited to 24 MiB each. Record a minute at 1080p or better and 30 fps. Retake flagged slots. The server samples the first minute at 10 Hz. Automatic checks are heuristics and cannot certify likeness.
7. In GaussianExpo open Avatar Studio and load the pending preview. Inspect the animated head against the original media. Reject to delete the session and refresh in Capture to edit. Approving moves the result to the new output directory and clears staged media. Refresh Capture to clear its temporary recordings. Imported originals remain yours. Stop the process after each session. After a crash inspect the private parent directory for abandoned temporary files.

## Current limits

Only neutral front and two three-quarter photos feed the existing GNM fit at 150,000 splats. The other views support quality checks and human comparison. The preview uses a temporary 600 × 68 float32 expression track with a subset of channels mapped from landmarks. The track is separate from the unchanged v1 bundle. This does not reconstruct individual strands, teeth, tongue or hidden surfaces from the other views. Do not approve an inaccurate preview.

- TODO(EXTERNAL) Supply the licensed local GNM Head v4 and perception files specified in HEAD_CAPTURE.md and a MediaPipe Face Landmarker task bundle with face blendshapes. No models or personal captures ship here.
- TODO(EXTERNAL) Verify camera orientation, audio routing, upload, review and deletion end to end on iOS and Android hardware with consented reference captures. Calibrate thresholds and test native Metal and Vulkan builds before release.

## Checks

Run node --test capture/guided.test.mjs and python -m unittest discover -s sidecar -p test_guided.py. Run npm run typecheck separately in each installed app. These checks require no personal media.

# Cloud reconstruction for mobile capture

Run one private Linux instance per capture. The standalone Rust crate separates engine logic from its CLI like Nitro Forge. It never links the mobile renderer or imports a Python model. The CLI launches the existing sidecar executable as a child, checks the v1 manifest, budget, file sizes and SHA-256 digests, then atomically promotes a staged fit to review. Native decoding still checks the contents. The root Cargo workspace and mobile dependencies are unchanged.

## Operator setup

Follow [guided capture](GUIDED_CAPTURE.md) for the private HTTPS proxy, client pairing, prerequisites and retention rules. Run under an unprivileged account on an isolated host with a private writable volume. Configure a request size limit, connection timeouts and no request logging. Never expose the loopback development server directly. Inject separate random STUDIO_TOKEN and AVATAR_READ_TOKEN values of at least 32 characters via the host secret manager. Give the phone only the first credential. Issue the read credential to the paired headset after approval. Rotate credentials per session.

```sh
cargo build --release --locked --manifest-path cloud/reconstruction/Cargo.toml
python sidecar/guided_server.py --models /private/models --task /private/face_landmarker.task \
  --output /private/approved --worker cloud/reconstruction/target/release/gaussian-reconstruction
```

Capture and review remain mobile-only. The phone sends eight views and the guided clip. Quality checks run before the worker. The current fit uses the front and both three-quarter photos. Other views do not add geometry. The 30-minute worker timeout terminates the process group. A failed fit never reaches review. Omit --worker for the existing local path.

Approval moves the result to the output directory. Only the three bundle files can be read with the headset credential. Raw inputs, preview motion and auxiliary files have no headset endpoint. The private output still includes preview motion and intermediate exports. Retain only bundle/ for long-term playback. To restart in read-only mode, set only AVATAR_READ_TOKEN, mount a trusted approved directory and run the following with a writable private parent directory.

```sh
python sidecar/guided_server.py --serve-approved --output /private/approved
```

## Spatial app handoff

Use an authenticated HTTPS transport scoped to a single immutable avatar origin. Implement read(name, maxBytes) using GET /manifest.json, /splats.ply and /rig.gnmpack with the reader bearer token. Reject redirects, non-200 responses and over-limit streams. Supply a native SHA-256 function returning lowercase hex.

```ts
import { fetchApprovedAvatar, loadHeadAvatar } from 'gaussianexpo';
const input = await fetchApprovedAvatar(read, 150000, sha256);
const { scene, rig } = await loadHeadAvatar(input);
```

The app owns ReactVision scene placement, live tracking and headset account pairing. Load once per approved version. No mobile camera library, raw video or Python is required by the headset. This API provides an app avatar, with no registration as a system persona.

## Verification and limits

Run cargo build --locked and cargo test --locked in cloud/reconstruction, then from the root run node --test cloud/reconstruction/client.test.mjs and python -m unittest discover -s sidecar -p test_cloud.py. The integration harness uses a synthetic CLI fixture. It tests orchestration and access boundaries without measuring likeness.

- TODO(EXTERNAL) Provide the local GNM Head v4 and perception assets listed in HEAD_CAPTURE.md, MediaPipe face_landmarker.task and a consented guided session for end-to-end evaluation. No FlexAvatar weights or new neural models are included.
- TODO(EXTERNAL) Validate rendering and live tracking in a ReactVision app on Vision Pro and Android XR hardware.
- This is a single-session service. Multi-user rollout requires account-bound token issuance, job isolation, storage lifecycle controls and capacity management. No cloud resources are provisioned by the repository.

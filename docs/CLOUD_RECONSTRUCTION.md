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

Use an authenticated HTTPS transport scoped to a single immutable avatar origin. Fetch /manifest.json, at most 65,536 bytes, with the reader bearer token. Then pass a `BundleSource` whose `read(path, expectedBytes)` fetches /splats.ply and /rig.gnmpack the same way. Reject redirects, non-200 responses and streams longer than `expectedBytes`. The engine verifies both SHA-256 digests and the splat cap before binding, so the app supplies no hash function.

```ts
import { Avatar } from 'gaussianexpo';
const manifest = new TextDecoder().decode(await fetchBounded('manifest.json', 65536));
const avatar = await Avatar.load(
  { manifest, read: (path, expectedBytes) => fetchBounded(path, expectedBytes) },
  { target: 'androidXR', maxSplatCount: 150000 },
);
```

The app owns ReactVision scene placement, live tracking and headset account pairing. Load once per approved version. No mobile camera library, raw video or Python is required by the headset. This API provides an app avatar, with no registration as a system persona.

## Verification and limits

Run cargo build --locked and cargo test --locked in cloud/reconstruction, then from the root run python -m unittest discover -s sidecar -p test_cloud.py. The engine's unit tests cover the client side: the splat cap before any read, exact asset lengths and digests. The integration harness uses a synthetic CLI fixture. It tests orchestration and access boundaries without measuring likeness.

- TODO(EXTERNAL) Provide the local GNM Head v4 and perception assets listed in HEAD_CAPTURE.md, MediaPipe face_landmarker.task and a consented guided session for end-to-end evaluation. No FlexAvatar weights or new neural models are included.
- TODO(EXTERNAL) Validate rendering and live tracking in a ReactVision app on Vision Pro and Android XR hardware.
- This is a single-session service. Multi-user rollout requires account-bound token issuance, job isolation, storage lifecycle controls and capacity management. No cloud resources are provisioned by the repository.

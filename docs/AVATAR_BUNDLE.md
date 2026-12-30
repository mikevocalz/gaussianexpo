# Avatar Bundle v1

The [JSON Schema](../packages/avatar-bundle/manifest.schema.json) fixes the directory envelope. Run `node packages/avatar-bundle/generate.mjs` to regenerate the schema, the `AvatarManifest` TypeScript type and the engine's serde types (`crates/gaussian-engine/src/manifest.rs`) from one field inventory. The generated Rust also checks the schema's enums, string lengths and digest pattern. Keep wire changes versioned.

## Loading

```ts
import { Avatar, getGaussianErrorCode } from 'gaussianexpo';

const avatar = await Avatar.load(
  { manifest, read: (path, expectedBytes) => readFromBundle(path, expectedBytes) },
  { target: 'androidXR', maxSplatCount: 150000 },
);
// avatar.profile is 'head-v4' or 'body-v4'. Pass avatar.scene to GaussianView.
// Call avatar.dispose() when the screen goes away.
```

`manifest` is `manifest.json` decoded as UTF-8. `read` resolves with the bundle file at `path` (`splats.ply`, `splats.spz` or `rig.gnmpack`) and must deliver exactly `expectedBytes` bytes. The app's transport must keep reads inside one bundle directory or origin, reject symlinks and redirects, and stop a stream at `expectedBytes`. Verify the origin of the manifest separately. SHA-256 detects corruption; it does not authenticate the sender.

The engine does the rest, in Rust, in this order. A failure rejects with the code shown, and anything already created is released.

1. Parse the manifest: at most 64 KiB, no unknown fields, every schema rule and the cross-field rules below (`E_MANIFEST_INVALID`). An invalid `maxSplatCount` is `E_INVALID_ARGUMENT`.
2. Compare `splatCount` with the smallest of the target's `splatBudget`, the device cap (150,000 for `visionOS27`, 300,000 for `androidXR`, 400,000 for `standalone`) and `maxSplatCount` (`E_CLOUD_TOO_LARGE`). This happens before any read.
3. Read the cloud, then the rig (`E_ASSET_READ` if `read` rejects or the length differs).
4. Check each SHA-256 (`E_HASH_MISMATCH`).
5. Decode both. The cloud must decode with no skipped splats, `splatCount` splats and `shDegree` (`E_FILE_INVALID`).
6. Derive the profile from the rig: 68 expressions and 4 joints is `head-v4`, 383 and 64 is `body-v4` (`E_PROFILE_UNSUPPORTED` otherwise).
7. Bind the cloud to the rig with the manifest's alignment (`E_FILE_INVALID` if it does not fit).

The cross-field rules: `visionOS27` uses `realitykit` with `bufferPadding` 256, `androidXR` uses `openxr-vulkan`, `standalone` uses `metal` or `vulkan`; every `splatBudget` and `splatCount` is above zero; `shDegree` is at least the target's; the alignment scale is positive and its rotation a unit quaternion; `refresh.sums` and `refresh.decoderSha256` appear together; the cloud and rig add up to at most 512 MiB; a `dynamic` entry has a nonzero rank and at most 16,777,216 texels, with `index` and `basis` lengths that match.

| Entry | Meaning |
| --- | --- |
| manifest.json | Version 1, source, nonempty provenance, format, up axis, count, SH degree, similarity alignment, targets, revision and payload lengths and SHA-256. |
| splats.ply or splats.spz | Unmodified decoder input. SH degree 1–3 and at least the selected target degree. SPZ carries axes. Existing direct .splat playback remains available outside the SH profile. |
| rig.gnmpack | GNM Body v4 compatible pack. Use baked identity or zero identity at bind. Uniform scale, unit quaternion x/y/z/w and translation in metres. |
| dynamic/index.bin | One little-endian uint32 row-major UV texel index per decoded splat, 0xffffffff for no residual. No skipped records. |
| dynamic/basis.bin | Little-endian float32 [rank,height,width,7]. Position XYZ in metres, RGB DC deltas and opacity delta, added to the current neutral attributes, before region fade. Row zero at top. No accumulated history. |
| dynamic/model.onnx | Optional expression graph for the named profile. Phase 3 owns ordered controls and normalization. |
| refresh/sums.bin | Optional opaque sidecar state tied to decoderSha256 and revision. Playback ignores its contents. |
| face_tracks.bin | Reserved opaque bytes. No tracking implementation. |

`Avatar.load` reads only the cloud and the rig. The manifest rules apply to the optional entries, but their files are not read. The bundle check below verifies their digests for bundles that tools write. Whatever reads them later must check index bounds and finite coefficients before use.

## Reproduction

From the repository root with Node 24 and a Vulkan or Metal adapter, run

```sh
export BUNDLE_FIXTURE="$(mktemp -d)/synthetic"
node packages/avatar-bundle/fixture.mjs "$BUNDLE_FIXTURE"
cargo test --manifest-path packages/avatar-bundle/rust/Cargo.toml --release
```

The fixture copies the existing synthetic PLY and writes a one-triangle root rig. `tests/bundle.rs` checks any bundle directory with the engine's own manifest rules and digests, for every target, and CI also runs it on the sidecar pipeline's output. `tests/parity.rs` compares bound offscreen pixels with the original asset. The engine's unit tests cover each refusal above. Neither needs a learned checkpoint. For full example builds, offline/* pull request branches require the preverified GNM cache. TODO(EXTERNAL) Supply the matching Body v4 NPZ on a cache miss. No private reference media belongs in CI.

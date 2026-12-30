# Avatar Bundle v1

The [JSON Schema](../packages/avatar-bundle/manifest.schema.json) fixes the directory envelope. Run `node packages/avatar-bundle/generate.mjs` to regenerate the schema, public TypeScript and standalone serde types from one field inventory. Keep wire changes versioned. The independent Rust manifest crate prevents test dependencies entering mobile builds.

## Ingestion

Call `loadAvatarBundle(source, target, deviceBudget?)` with target visionOS27, androidXR or standalone. Supply manifest as UTF-8 text, read(relativePath, expectedBytes) returning an owned ArrayBuffer and sha256(buffer) returning lowercase hex from a trusted native digest provider. The host adapter must restrict access to a single directory, reject symlinks and bound reads before allocation. Verify the origin of the manifest independently. Checksums detect corruption and do not authenticate a sender.

The reader accepts fixed paths only. The manifest is capped at 65,536 JS code units and declared payloads at 512 MiB combined. The first phase supports one variant per directory. Capacity rejection occurs before payload reads using the smallest project, manifest and device budget. The host can offer a smaller variant or an authorized streaming session. No automatic uploads.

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

Every declared entry passes length and digest checks before Nitro loads the cloud and rig. The result carries scene, rig, binding, maxDistance, manifest and optional verified dynamic buffers. The loader never runs a graph. Phase 4 must check index bounds and finite coefficients before use. Missing dynamic data goes directly through GaussianScene.load, GnmRig.load and bindToRig. No render loop changes.

## Reproduction

From the repository root with Node 24 and a Vulkan or Metal adapter, run

```sh
export BUNDLE_FIXTURE="$(mktemp -d)/synthetic"
node packages/avatar-bundle/fixture.mjs "$BUNDLE_FIXTURE"
node packages/avatar-bundle/test.mjs
cargo test --manifest-path packages/avatar-bundle/rust/Cargo.toml --release
```

The fixture copies the existing synthetic PLY and writes a one-triangle root rig. The Node tests exercise the ingestion boundary with test doubles. Rust verifies the shared fixture and compares bound offscreen pixels with the original asset. Neither needs a learned checkpoint. For full example builds, offline/* pull request branches require the preverified GNM cache. TODO(EXTERNAL) Supply the matching Body v4 NPZ on a cache miss. No private reference media belongs in CI.

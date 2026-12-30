# Asset pipeline

GaussianExpo renders an existing Gaussian-splat cloud. It does not reconstruct splats from photographs. A GNM rig is optional; it supplies a parametric human surface and joint/expression model so a compatible cloud can deform.

## Supported formats

| Format | Support | Notes |
| --- | --- | --- |
| Binary PLY | Supported | 3D Gaussian Splatting trainer layout |
| Niantic SPZ | v2, v3, v4 | Axis convention stored in file |
| .splat | Supported | Headerless, 32 bytes per splat; specify format: 'splat' |
| KSplat / SOG | Not supported | No decoder included |
| SuperSplat compressed PLY | Not supported | Generic PLY support does not include this encoding |

The decoder treats input as untrusted, validates lengths and limits decoded cloud memory to 512 MiB. Invalid or degenerate splats may be skipped; inspect skippedCount after loading.

## Coordinate conventions

For PLY and .splat, upAxis is y-down or y-up. The loader defaults to y-down, matching common 3DGS trainer output. SPZ stores its own convention.

A GNM bind expects the cloud in the rig's rest-pose coordinate space. If it differs, supply Alignment with scale, unit quaternion rotation and translation in metres. Transform order: scale, rotation, translation.

Check `maxDistanceM` on the binding that bindToRig returns, and visually validate alignment. The distance is a diagnostic, not a universal quality score.

## Generate the example assets

From the repository root:

~~~sh
npm run gnm:fetch
~~~

The script downloads Google's GNM Body v4 NPZ model from the published Hugging Face location, verifies it against a pinned SHA-256 checksum, packs a cropped bust-and-hands rig into example/assets/persona.gnmpack (baking the average identity), and generates example/assets/mannequin.splat.

Generated assets are local build outputs and are not committed as raw model data. The script needs network access to the model host, Rust dependencies available to Cargo, and sufficient disk space.

## Create a rig pack

The packer is part of gaussian-gnm and enabled with the npz feature:

~~~sh
cargo run --release -p gaussian-gnm --features npz --bin gnm-pack -- \
  .cache/gnm_body.npz output/person.gnmpack --bake-identity average
~~~

Baking identity reduces the example pack from roughly 54 MB to roughly 13.5 MB. A baked pack has identityCount === 0; expression and joint animation remain available. Without baking, identity coefficients remain available and the pack is larger.

Read parameter counts and joint names from the loaded rig. Do not assume a different model pack has the same coefficient layout.

## Generate an OpenXR-to-GNM projection matrix

`gaussian-xr` accepts a row-major 68 × expression-length projection matrix. For GNM Head v4, generate the pinned matrix from Google's public Apache-2.0 HEAD and OPENXR_HEAD models:

~~~sh
mkdir -p .cache
curl --fail --location --output .cache/gnm_head.npz \
  https://huggingface.co/google/gnm-v4/resolve/main/v4_0/gnm_head.npz
curl --fail --location --output .cache/gnm_openxr_head.npz \
  https://huggingface.co/google/gnm-v4/resolve/main/v4_0/gnm_openxr_head.npz
python3 scripts/generate-openxr-projection.py \
  --head .cache/gnm_head.npz \
  --openxr-head .cache/gnm_openxr_head.npz \
  --output .cache/openxr_to_gnm_head_v4.f32le
~~~

The script requires NumPy, verifies both input SHA-256 checksums, and refuses to write a matrix unless the generated 68 × 383 little-endian float32 output has SHA-256 `9c8c2c8e3b1713c6eae68fbdeaffc841a9de7f4cd382dc45a747e2334768e58a`. It also writes provenance metadata next to the matrix. The matrix is a generated local asset; it is not currently committed or packed into `.gnmpack`.

This is a GNM Head conversion artifact. GNM Body v4 exposes the same 383 expression names, but this repository has not yet validated numerical or visual equivalence when reusing the matrix for Body rigs. Treat Body use as experimental until that gate exists.

## Licensing

GNM is Google's model and is separately licensed under Apache-2.0. GaussianExpo's MIT license does not grant rights to redistribute GNM weights. Review Google's [GNM repository and license](https://github.com/google/GNM) before distributing model assets or derived packs.

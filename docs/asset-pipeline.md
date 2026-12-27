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

Check the maximum surface distance returned by bindToRig and visually validate alignment. The distance is a diagnostic, not a universal quality score.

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

## Licensing

GNM is Google's model and is separately licensed under Apache-2.0. GaussianExpo's MIT license does not grant rights to redistribute GNM weights. Review Google's [GNM repository and license](https://github.com/google/GNM) before distributing model assets or derived packs.

# Skin refinement (Stage A)

The [skin refinement stage](../sidecar/skin_refinement.py) evens out blotches, uneven pigmentation, glare, reconstruction discoloration and texture seams on GNM Head v4 avatars. It keeps pores, freckles and the person's own complexion. It runs once in the Python sidecar, after identity fitting and Gaussian sampling and before the Avatar Bundle is written:

Capture → identity fitting → Gaussian reconstruction → multi-view skin refinement → Avatar Bundle → native rendering

There is no runtime inference and no per-frame work. The Rust decoders, Nitro v1, the Metal and Vulkan shaders and the JS API are unchanged. The bundle keeps the v1 format, splat count, order and every attribute except the SH DC colour of eligible skin splats.

## Where it runs

- `sidecar/reconstruct_head.py` always runs the stage. It estimates reference skin colours from the registered front, left and right photographs and the identity fit, then passes them to `studio.build`. Pass settings as a JSON object with `--skin-refinement '{"strength": 0.8}'`. Invalid settings are rejected before fitting starts.
- `sidecar/studio.py HEAD_GLB OUT --models "$MODELS"` refines an existing Head export. Without photographs it uses robust medians of the reconstruction's own skin. Without `--models` Studio writes the bundle unrefined, as before.
- `python -m sidecar.skin_refinement BUNDLE OUT --models "$MODELS" --settings '{...}'` writes a refined copy of an existing Studio Head v4 bundle. It checks the source digests, rewrites only `f_dc_0..2` of changed splats, copies `rig.gnmpack` byte for byte and regenerates the `splats` size and SHA-256 in `manifest.json`. The source bundle is never modified and the destination must not exist.

`MODELS` is the local GNM v4_0 directory from [Head capture](HEAD_CAPTURE.md). The stage reads `gnm_openxr_head.npz` after `gnm_head.verify_archives` checks both published digests.

The learned `sidecar/pipeline.py` path is not wired. It has no trained checkpoint, and its label IDs have no defined anatomy. The Body v4 `tools/persona` exporter writes `persona.splat`, not an Avatar Bundle, and is also out of scope.

## Settings

| Setting | Default | Meaning |
| --- | ---: | --- |
| enabled | true | Run the stage. false leaves the colours untouched. |
| strength | 1.0 | 0.0–1.0. 0 produces byte-identical splat data. |
| preserveDetail | true | Protect distinctive dark markings such as freckles and moles: splats darker than their broad surround by 10–22 levels are feathered out of the mask. |
| preserveComplexion | true | Remove the mask-weighted mean change per channel, so the average skin colour and undertone of the refined area are unchanged. false applies the formula exactly. |
| fineSigmaMm, fineNeighbors | 1.35, 24 | Fine neighbourhood. |
| broadSigmaMm, broadNeighbors | 6.8, 260 | Broad neighbourhood. |
| midFrequencyReduction | 0.67 | Weight of broad − fine. |
| fineFrequencyReduction | 0.16 | Weight of fine − original. |
| chromaCorrection | 0.38 | Chromatic correction weight. |
| luminanceCorrection | 0.26 | Luminance correction weight. |
| highlightCompression | 22 | Highlight compression in levels. |
| noseStrength | 0.64 | Strength multiplier on the nose. |
| aiReferenceRefinement | false | See below. true fails with `ProviderUnavailable`. |

## Method

Positions are in millimetres. A KD-tree is built over eligible splats. Neighbour weights are `exp(-0.5*(d/sigma)^2) * max(0.04, skinConfidence)`, normalised. Neighbours get full weight when the dot product of the surface normals is 0.5 or more, falling to none at 0 or less. Neighbours on a different mesh component get no weight. Hair, beard and protected splats are outside the tree. RGB is 0–255, luminance weights are [0.25, 0.63, 0.12] and chroma is `rgb − luminance(rgb)`.

```
luminanceCorrection = clamp(targetLuminance − broadLuminance, −48, 16) × 0.26
highlightCompression = smoothstep(152, 210, broadLuminance) × 22
chromaticCorrection = 0.38 × clamp(targetChroma − broadChroma, −31, 31)
colorCorrection = luminanceCorrection − highlightCompression + chromaticCorrection
change = (0.67 × (broad − fine) + 0.16 × (fine − original) + colorCorrection) × skinMask × strength
refined = clamp(original + change, 0, 255)
```

The stage converts with `RGB = (0.5 + 0.28209479 × SH_DC) × 255` and back with `SH_DC = (RGB/255 − 0.5)/0.28209479`, and only for splats that change.

### Masks

The masks come from GNM Head v4 anatomical vertex groups, carried by the fitted mesh. Studio's rig vertex order is recovered from the model's skin split and UV seams and checked against the rig's triangles, so no facial coordinates are hard-coded.

- **Eligible:** forehead, temples, cheeks, zygomatic, infraorbital and parotid regions, nose, chin and the skin regions around the lips, on `skin_exterior`.
- **Protected:** brow regions, orbital regions (eyelids and lashes), eye sockets, eyes, irises, pupils and sclera, upper and lower lip, mouth sock, teeth, gums, tongue and ears. Everything outside the face (`hockey_mask`) is also protected: scalp, hairline, neck, clothing and accessories.
- **Feathering:** the mask rises from 1.5 mm to 9 mm away from protected vertices and from 2 mm to 20 mm away from the face outline, so low-frequency changes do not end in a visible seam. Splats more than 0.6–1.2 mm off the fitted surface, such as separate hair, beard or accessory samples, are excluded.
- **Hair, beard and stubble:** compared with the person's own reference skin, splats whose own or 1.35 mm local luminance falls to 55–85% of it are feathered out. The thresholds are relative, so dark complexions are not treated as hair.
- **Markings:** see preserveDetail above.

### Reference colours

Robust weighted medians are estimated separately for the forehead, left cheek, right cheek, temples and nose.

- From photographs, each registered view contributes per region with weight visibility × viewing angle² × sample confidence. A vertex depth test handles occlusion, and clipped or black pixels are ignored. The views are blended by their total weight.
- From the reconstruction, the forehead, temples and nose give an anchor colour. Splats much darker than the anchor are excluded as hair or beard. A region that is mostly hair, such as a bearded cheek, is dropped rather than averaged.

The per-splat target blends the region colours by distance to each region, with a 15 mm falloff, which gives a seamless field. The colour correction fades out further than 25 mm from any reliable region. The targets are always the person's own colours. The stage never pulls skin toward a canonical tone. With preserveComplexion, the average colour does not change, so dark skin is never lightened.

### Quality gate

The stage refuses its own result (`RejectedRefinement`) if less than 70% of fine luminance detail survives (waxy skin) or if, with preserveComplexion, the mean luminance drifts by more than 2 levels. The report records detail retention, mean shift, the reference source and colours, and a settings fingerprint.

## Provenance

Avatar Bundle v1 has no extensible metadata field, so the stage appends to the existing `provenance` string, for example `… Skin refinement v1: strength 1.00, photographs references, 41234 skin splats, settings 6c6a5bbaf157.` The stage fails rather than truncating if the string would exceed the schema's 512 characters.

## Optional AI reference refinement

`aiReferenceRefinement: true` raises `ProviderUnavailable`. When this was written (December 2026), no official Qwen-Image-3.5 checkpoint and inference interface were published under the Qwen organisation on Hugging Face, so the provider cannot be validated here, and no substitute is used. Photographs are never uploaded. A future provider may only produce low-frequency colour guidance, never replace the original photographs, and must be enabled explicitly.

## Dependencies

NumPy and SciPy (`cKDTree`) are already sidecar dependencies, and Pillow is used for photographs. No new dependency is needed.

## Tests

```sh
python -m unittest sidecar.test_skin_refinement -v
```

The tests generate synthetic heads with GNM Head v4 group names, dark, medium and light complexions, pore noise, fine wrinkles, blotches, a specular highlight, a freckle, hair and a beard, and different facial proportions. They cover blotch and seam reduction, complexion preservation, detail retention, highlight compression, protection of eyes, lips, brows, hair and beard with no halo, nose strength, photograph references from three registered synthetic cameras with different exposures, geometry and rig preservation, determinism, zero-strength parity, checksum and provenance regeneration, an identical PLY header and size (no extra mobile cost), the waxy-skin gate and the unavailable AI provider. They need no model files or captures.

Synthetic fixtures do not establish likeness. Compare before and after renders of real avatars with identical lighting, cameras and expressions. Use frontal, three-quarter and profile views and smiling, blinking, talking and rotating sequences. Reject waxy skin, reshaping, colour halos, blurred facial hair or loss of identity. Keep captures and renders private.

Known limits: a 4 mm-period fine wrinkle loses about 30% of its contrast, because the specified 1.35 mm fine neighbourhood treats it as mid frequency (pores keep about 85%). Light-coloured beards are not separated by luminance. Without photographs, the references are only as good as the reconstruction's own skin.

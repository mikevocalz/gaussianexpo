# Ava256 research integration

Status: proposed; no dataset, trained weights, or implementation qualification is included in this document. Reuse the persona exporter, material evidence and close-up acceptance tools that merged in #13 (`5c9fa19`) instead of duplicating them.

## Sources and boundaries
- https://huggingface.co/datasets/myned-ai/Ava256-FLAME-GNM
- https://huggingface.co/datasets/LinzhouLi/RealDenseFace-Ava256
- https://github.com/google/GNM

Ava256 derivatives are CC BY-NC 4.0; verify all upstream terms, consent and intended use before downloading or running research. No commercial training, distribution or production use without appropriate rights. Keep data and derived artifacts outside release builds and Git; use synthetic fixtures in CI. Pin dataset revisions and model hashes. Do not upload private persona captures.

## Implementation work packages
1. Offline opt-in loader: validate schema.json, aligned frame IDs, finite vertices, camera intrinsics/extrinsics and millimetre units. Reject suspect frames; preserve missing dental labels as missing. Report coverage by subject and expression. Use disjoint subject splits, and separate camera holdouts.
2. Retarget FLAME 2023 / GNM head v3 to existing GNM Body v4 via verified surface correspondences and semantic expression mappings, never by assuming equal indices. Validate neutral shape, coordinate basis, dental transforms and expression residuals. Preserve v4 runtime ABI.
3. Add anatomical supervision to FlexAvatar++ reconstruction and dynamic Gaussian binding; evaluate RAGA, GauBlend and GHARP independently against baseline. Do not claim parity without measured results. Keep identity and expression separate.
4. Personalized oral reconstruction: use authorized local reference images/video for tooth shape, tongue and lip seal. Ava256 only supplies estimated tooth placement and rest tongue, not personalized dental shape or tongue motion. Keep upper arch skull-fixed and lower arch jaw-driven; test clipping and independent tongue motion.
5. Expression/gaze: evaluate calibrated eye rotations, blink occlusion, jaw and lip motion, speech visemes and temporal stability on actual continuous capture (Ava256 frames are sparse).
6. Benchmark per-region geometry and held-out reprojection, dental error, silhouette, lip closure and identity consistency; report median and tail errors, missingness and failure cases. Dataset labels are estimates, not ground truth. Use exact registered vertices rather than assuming parameters alone reproduce them.
7. Hair, beard and eyewear: retain independent geometry/material layers and test rear head, hairline, braids, jawline, skin tone consistency, glare and occlusion against private authorized capture; dataset does not solve these.
8. Native XR: retain Rust/Nitro v1 and Expo SDK 59, Metal/Vulkan; test physical visionOS and Android XR devices for transparent bust presentation, gaze, expression latency, frame pacing, memory and thermal behavior. No Expo modules or web rendering fallback. Zustand for app state.
9. Provenance and release gate: track dataset/model terms and artifact lineage, fail closed on restricted assets in production packaging, and require independent review.

## Acceptance
- Synthetic loader tests cover mismatched frames, invalid cameras, missing labels, suspect frames and nonfinite geometry.
- Retargeting tests use pinned model topology and report correspondence and expression errors; no silent fallback.
- Compare baseline and new pipeline on identical holdouts; establish thresholds before evaluation.
- Reuse the integration tests from #13 and the close-up evidence matrix from #7, both on `main`; add per-region regression cases.
- Record actual device and private likeness results separately from synthetic checks. No completion claim until implementation, tests and evidence exist.
- Consult repository agent instructions and available Margelo native/API, React Native, Expo, Rust, Blender and XR skills before implementation; record actual resources used, not assumed availability.

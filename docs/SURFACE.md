# Preserving face attachments

For a verified mesh and its decoded cloud, pass one optional triangle ID per
splat to SurfaceBinding::with_surface_map. The triangle determines the surface,
and the closest point on that triangle determines the local frame. Unlabelled
splats use existing nearest binding. The old constructor remains unchanged.
A load-time pass replaces selected anchors. Placement has no new frame cost.
Test with two coincident surfaces moving apart, malformed maps and fallback.

Use sidecar.surface.surface_ids to audit connected surfaces. Disconnected
components cannot identify upper vs lower lids on shared skin. Semantic labels
must come from topology-specific masks. Reject mismatched rig, cloud, or
triangle-order hashes before passing an asset map. No automatic mapping across
Head and Body. local_contrast extracts a bounded local signal within visible
regions. It cannot separate specular from pigment or recover occluded texture.

No changes to bundle v1, decoders or shaders. This is an internal Rust entry
point. A native loader still needs an agreed map descriptor and Nitro plumbing.
The private evaluation harness keeps diagnostic maps outside the bundle.

TODO(EXTERNAL) Supply compatible GNM Head v4 and OpenXR Head v4 archives with
topology hashes, named lid, dental, gum and tongue masks and paired neutral
and expressive evaluator fixtures. For relighting and motion evaluation supply
calibrated multi-light portraits, held-out yaw views and a compatible trained
residual checkpoint. Validate on hardware before claiming headset performance.

/// Viewing distance at or below which near-field rendering precautions are required.
pub const CLOSE_NEAR_FIELD_DISTANCE_M: f32 = 0.5;

/// Splat path selected for the current camera distance.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SplatLodPath {
    /// Normal whole-cloud path.
    Full,
    /// Chunked path intended to bound overdraw and near-plane work for close inspection.
    ChunkedNearField,
}

/// Selects the splat path for a viewing distance in metres.
#[must_use]
pub fn select_near_field_path(viewing_distance_m: f32) -> SplatLodPath {
    if viewing_distance_m.is_finite() && viewing_distance_m <= CLOSE_NEAR_FIELD_DISTANCE_M {
        SplatLodPath::ChunkedNearField
    } else {
        SplatLodPath::Full
    }
}

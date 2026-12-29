//! Assertions for close-viewing render safety policy.

use gaussian_xr::{SplatLodPath, select_near_field_path};

#[test]
fn gap_r_001_close_viewing_distance_selects_chunked_near_field_path() {
    assert_eq!(select_near_field_path(0.51), SplatLodPath::Full);
    assert_eq!(select_near_field_path(0.5), SplatLodPath::ChunkedNearField);
    assert_eq!(select_near_field_path(0.4), SplatLodPath::ChunkedNearField);
}

//! Assertions for the OpenXR-to-GNM projection boundary.

use gaussian_xr::{
    ANDROID_XR_BLENDSHAPE_COUNT, CanonicalBlendshape, OpenXrToGnmProjection, adapt_android_xr,
};

#[test]
fn axr_g_001_openxr_to_gnm_projection_uses_openxr_rows_and_pca_columns() {
    let expression_len = 2;
    let mut matrix = vec![0.0; ANDROID_XR_BLENDSHAPE_COUNT * expression_len];
    matrix[CanonicalBlendshape::JawDrop as usize * expression_len] = 2.0;
    matrix[CanonicalBlendshape::LipsToward as usize * expression_len + 1] = -3.0;
    let projection = OpenXrToGnmProjection::from_row_major(matrix, expression_len).unwrap();

    let mut input = [0.0; ANDROID_XR_BLENDSHAPE_COUNT];
    input[CanonicalBlendshape::JawDrop as usize] = 0.5;
    input[CanonicalBlendshape::LipsToward as usize] = 0.25;
    let frame = adapt_android_xr(&input, &[1.0, 1.0, 1.0]).unwrap();

    assert_eq!(projection.project(&frame), vec![1.0, -0.75]);
}

#[test]
fn axr_g_002_projection_rejects_wrong_size_and_non_finite_matrix_values() {
    assert!(OpenXrToGnmProjection::from_row_major(vec![0.0; 3], 2).is_err());

    let mut matrix = vec![0.0; ANDROID_XR_BLENDSHAPE_COUNT * 2];
    matrix[7] = f32::INFINITY;
    assert!(OpenXrToGnmProjection::from_row_major(matrix, 2).is_err());
}

#[test]
fn axr_g_003_projection_loads_little_endian_row_major_bytes() {
    let expression_len = 1;
    let mut matrix = vec![0.0f32; ANDROID_XR_BLENDSHAPE_COUNT];
    matrix[CanonicalBlendshape::JawDrop as usize] = 4.0;
    let bytes: Vec<u8> = matrix.iter().flat_map(|value| value.to_le_bytes()).collect();
    let projection = OpenXrToGnmProjection::from_le_bytes(&bytes, expression_len).unwrap();

    let mut input = [0.0; ANDROID_XR_BLENDSHAPE_COUNT];
    input[CanonicalBlendshape::JawDrop as usize] = 0.25;
    let frame = adapt_android_xr(&input, &[1.0, 1.0, 1.0]).unwrap();

    assert_eq!(projection.project(&frame), vec![1.0]);
    assert!(OpenXrToGnmProjection::from_le_bytes(&bytes[..bytes.len() - 1], expression_len).is_err());
}

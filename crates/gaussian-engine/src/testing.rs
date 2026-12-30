//! Small inputs for unit tests.

use gaussian_core::{GaussianCloud, GaussianSplat};

pub(crate) fn push<T: bytemuck::NoUninit>(out: &mut Vec<u8>, values: &[T]) {
    out.extend_from_slice(bytemuck::cast_slice(values));
}

pub(crate) fn push_array<T: bytemuck::NoUninit>(out: &mut Vec<u8>, values: &[T]) {
    push(out, &[u32::try_from(values.len()).unwrap()]);
    push(out, values);
}

/// One triangle with one joint, its vertices in `regions`. Expression channel 0 moves vertex 0 by
/// +1 m in x.
pub(crate) fn pack(regions: [u8; 3]) -> Vec<u8> {
    let mut out = b"GNMP".to_vec();
    push(&mut out, &[1u32]);
    push_array(&mut out, &[[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    push_array(&mut out, &regions);
    push_array(&mut out, &[1.0f32; 3]);
    push_array(&mut out, &[[0u32, 1, 2]]);
    push(&mut out, &[0u32]);
    push(&mut out, &[1u32]);
    push(&mut out, &[1.0f32]);
    push_array(&mut out, &[0u16]);
    push_array(&mut out, &[[1i16, 0, 0]]);
    push_array(&mut out, b"root");
    push_array(&mut out, &[0u32]);
    push_array(&mut out, &[[0.0f32; 3]]);
    push_array::<[f32; 3]>(&mut out, &[]);
    push_array(&mut out, &[[1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]]);
    push_array(&mut out, &[0u32]);
    push_array(&mut out, &[u32::MAX]);
    push_array(&mut out, &[0.0f32]);
    push(&mut out, &[1u32]);
    push_array(&mut out, &[0u8; 3]);
    push_array(&mut out, &[1.0f32; 3]);
    out
}

/// Forty splats spread around the test triangle.
pub(crate) fn cloud() -> GaussianCloud {
    let mut cloud = GaussianCloud::default();
    for i in 0..40_u8 {
        let t = f32::from(i) / 40.0;
        let splat = GaussianSplat {
            position: [t, t * 0.5, 0.0],
            scale: [0.01; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            opacity: 1.0,
            color_dc: [0.0; 3],
        };
        cloud.push(splat, &[]).unwrap();
    }
    cloud
}

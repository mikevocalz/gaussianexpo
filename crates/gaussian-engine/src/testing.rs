//! Small inputs for unit tests.

use std::fmt::Write;

use gaussian_core::{GaussianCloud, GaussianSplat};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// 100 splats of degree 3, Y up.
pub(crate) const CLOUD: &[u8] = include_bytes!("../../gaussian-io/tests/fixtures/synthetic.ply");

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
    rig_pack(regions, 1, 1)
}

/// One triangle with `expressions` channels that each move vertex 0 by +1 m in x, and `joints`
/// joints that all hang from the first.
pub(crate) fn rig_pack(regions: [u8; 3], expressions: usize, joints: usize) -> Vec<u8> {
    let names: Vec<String> = (0..joints).map(|i| format!("joint{i}")).collect();
    named_rig_pack(regions, expressions, &names.iter().map(String::as_str).collect::<Vec<_>>())
}

/// Like [`rig_pack`], with the given joint names.
pub(crate) fn named_rig_pack(regions: [u8; 3], expressions: usize, names: &[&str]) -> Vec<u8> {
    let joints = names.len();
    let mut out = b"GNMP".to_vec();
    push(&mut out, &[1u32]);
    push_array(&mut out, &[[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    push_array(&mut out, &regions);
    push_array(&mut out, &[1.0f32; 3]);
    push_array(&mut out, &[[0u32, 1, 2]]);
    push(&mut out, &[0u32]);
    push(&mut out, &[u32::try_from(expressions).unwrap()]);
    for _ in 0..expressions {
        push(&mut out, &[1.0f32]);
        push_array(&mut out, &[0u16]);
        push_array(&mut out, &[[1i16, 0, 0]]);
    }
    push_array(&mut out, names.join("\n").as_bytes());
    push_array(&mut out, &vec![0u32; joints]);
    push_array(&mut out, &vec![[0.0f32; 3]; joints]);
    push_array::<[f32; 3]>(&mut out, &[]);
    push_array(&mut out, &vec![[1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]; joints]);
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

/// A Head v4 rig: 68 expressions and 4 joints.
pub(crate) fn head() -> Vec<u8> {
    rig_pack([0; 3], 68, 4)
}

fn payload(bytes: &[u8]) -> Value {
    let sha256 = Sha256::digest(bytes).iter().fold(String::new(), |mut hex, b| {
        write!(hex, "{b:02x}").unwrap();
        hex
    });
    json!({ "bytes": bytes.len(), "sha256": sha256 })
}

/// A v1 manifest for [`CLOUD`] and `pack`.
pub(crate) fn manifest(pack: &[u8]) -> Value {
    json!({
        "version": 1, "provenance": "unit test", "source": "prebuilt", "format": "ply", "upAxis": "y-up",
        "splatCount": 100, "shDegree": 3, "splats": payload(CLOUD), "rig": payload(pack),
        "alignment": { "scale": 1, "rotation": { "x": 0, "y": 0, "z": 0, "w": 1 },
                       "translation": { "x": 0, "y": 0, "z": 0 } },
        "targets": {
            "visionOS27": { "backend": "realitykit", "splatBudget": 150_000, "shDegree": 1, "bufferPadding": 256 },
            "androidXR": { "backend": "openxr-vulkan", "splatBudget": 300_000, "shDegree": 1 },
            "standalone": { "backend": "metal", "splatBudget": 400_000, "shDegree": 2 }
        },
        "refresh": { "version": 0, "accumulation": "visibility-angle-weighted-uv-sums" }
    })
}

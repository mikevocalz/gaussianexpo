//! Checks the decoders against files written and read by the reference implementation.

use gaussian_core::{GaussianCloud, SourceAxes};
use gaussian_io::{DecodeError, Format, decode};

const V2: &[u8] = include_bytes!("fixtures/v2.spz");
const V3: &[u8] = include_bytes!("fixtures/v3.spz");
const V4: &[u8] = include_bytes!("fixtures/v4.spz");
const PLY: &[u8] = include_bytes!("fixtures/synthetic.ply");

fn close(a: &[f32], b: &[f32], tolerance: f32) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() <= tolerance)
}

fn assert_same(actual: &GaussianCloud, expected: &GaussianCloud) {
    assert_eq!(actual.len(), expected.len());
    assert_eq!(actual.sh_degree(), expected.sh_degree());
    for (i, (a, b)) in actual.splats().iter().zip(expected.splats()).enumerate() {
        assert!(close(&a.position, &b.position, 1e-5), "position {i}");
        assert!(close(&a.scale, &b.scale, 1e-5), "scale {i}");
        assert!(close(&a.rotation, &b.rotation, 1e-5), "rotation {i}: {a:?} {b:?}");
        assert!(close(&a.color_dc, &b.color_dc, 1e-5), "colour {i}");
        assert!((a.opacity - b.opacity).abs() < 1e-5, "opacity {i}");
    }
    assert_eq!(actual.sh_rest(), expected.sh_rest());
}

#[test]
fn spz_matches_the_reference_decoder() {
    let expected: [&[u8]; 3] = [
        include_bytes!("fixtures/v2.expected.ply"),
        include_bytes!("fixtures/v3.expected.ply"),
        include_bytes!("fixtures/v4.expected.ply"),
    ];
    for (spz, ply) in [V2, V3, V4].into_iter().zip(expected) {
        let actual = decode(spz, None, SourceAxes::YUp).unwrap();
        let expected = decode(ply, None, SourceAxes::YUp).unwrap();
        assert_eq!((actual.cloud.len(), actual.skipped), (100, 0));
        assert_same(&actual.cloud, &expected.cloud);
    }
}

#[test]
fn spz_ignores_the_axes_argument() {
    let up = decode(V4, None, SourceAxes::YUp).unwrap();
    let down = decode(V4, None, SourceAxes::YDown).unwrap();
    assert_same(&up.cloud, &down.cloud);
}

#[test]
fn every_truncation_is_an_error() {
    for file in [V2, V3, V4, PLY] {
        for length in (0..file.len()).step_by(7) {
            assert!(decode(&file[..length], None, SourceAxes::YUp).is_err(), "{length} bytes");
        }
    }
}

#[test]
fn corrupted_bytes_never_panic() {
    for file in [V2, V3, V4, PLY] {
        let mut bytes = file.to_vec();
        for i in (0..bytes.len()).step_by(3) {
            let original = std::mem::replace(&mut bytes[i], 0xff);
            let _ = decode(&bytes, None, SourceAxes::YUp);
            bytes[i] = original;
        }
    }
}

#[test]
fn false_splat_counts_are_rejected_before_allocating() {
    let mut spz = V4.to_vec();
    spz[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(decode(&spz, None, SourceAxes::YUp), Err(DecodeError::TooLarge(_))));

    // Under the limit for degree 0, but not with the view-dependent colour that this file has.
    spz[8..12].copy_from_slice(&5_000_000_u32.to_le_bytes());
    assert!(matches!(decode(&spz, None, SourceAxes::YUp), Err(DecodeError::TooLarge(5_000_000))));

    let ply = String::from_utf8_lossy(&PLY[..60]).replace("vertex 100", "vertex 3333333");
    let ply = [ply.as_bytes(), &PLY[60..]].concat();
    assert!(matches!(decode(&ply, None, SourceAxes::YUp), Err(DecodeError::Truncated(_))));
}

#[test]
fn spz_with_a_custom_coordinate_system_is_refused() {
    let mut spz = V4.to_vec();
    spz[14] |= 0x2;
    spz[16..20].copy_from_slice(&44_u32.to_le_bytes());
    let record = [0xADBE_0003_u32, 4, 1].map(u32::to_le_bytes).concat();
    spz.splice(32..32, record);
    assert!(matches!(decode(&spz, None, SourceAxes::YUp), Err(DecodeError::Unsupported(_))));
}

#[test]
fn splat_records_decode() {
    let mut record = Vec::new();
    for value in [1.0_f32, 2.0, 3.0, 0.1, 0.2, 0.3] {
        record.extend(value.to_le_bytes());
    }
    record.extend([255, 0, 128, 204, 255, 128, 128, 128]);
    assert!(matches!(decode(&record, None, SourceAxes::YUp), Err(DecodeError::UnknownFormat)));

    let decoded = decode(&record, Some(Format::Splat), SourceAxes::YUp).unwrap();
    let splat = decoded.cloud.splats()[0];
    assert_eq!(splat.position, [1.0, 2.0, 3.0]);
    assert!(close(&splat.scale, &[0.1, 0.2, 0.3], 1e-6));
    assert!(close(&splat.rotation, &[0.0, 0.0, 0.0, 1.0], 1e-6));
    assert!(close(&splat.base_color().to_array(), &[1.0, 0.0, 128.0 / 255.0], 1e-5));
    assert!((splat.opacity - 0.8).abs() < 1e-6);
}

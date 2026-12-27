use gaussian_core::{GaussianCloud, GaussianSplat, glam::Vec3};

use crate::{DecodeError, Decoded, check_count, normalized};

const RECORD: usize = 32;

pub(crate) fn decode(bytes: &[u8]) -> Result<Decoded, DecodeError> {
    let (records, rest) = bytes.as_chunks::<RECORD>();
    if !rest.is_empty() {
        return Err(DecodeError::Malformed("length is not a multiple of 32 bytes".into()));
    }
    let mut cloud = GaussianCloud::try_with_capacity(0, check_count(records.len(), 0)?)?;
    let mut skipped = 0;
    for record in records {
        let float = |i: usize| f32::from_le_bytes([record[i], record[i + 1], record[i + 2], record[i + 3]]);
        let unit = |i: usize| f32::from(record[i]) / 255.0;
        let signed = |i: usize| (f32::from(record[i]) - 128.0) / 128.0;
        let splat = GaussianSplat {
            position: [float(0), float(4), float(8)],
            scale: [float(12), float(16), float(20)],
            rotation: normalized([signed(29), signed(30), signed(31), signed(28)]),
            opacity: unit(27),
            color_dc: GaussianSplat::dc_from_color(Vec3::new(unit(24), unit(25), unit(26))),
        };
        skipped += usize::from(cloud.push(splat, &[]).is_err());
    }
    Ok(Decoded { cloud, skipped })
}

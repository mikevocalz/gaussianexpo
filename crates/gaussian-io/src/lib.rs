//! Decoders for PLY, SPZ and `.splat` Gaussian clouds.
//!
//! Input is treated as untrusted. Sizes that a header claims are checked against the
//! bytes that are present before anything is allocated. A small compressed file can hold a
//! huge cloud, so [`MAX_CLOUD_BYTES`] also limits the decoded size.

mod ply;
mod splat;
mod spz;

use std::collections::TryReserveError;

use gaussian_core::{GaussianCloud, SourceAxes};

/// Memory that a decoded cloud may take. It fits 3.6 million splats of degree 3, or 9.5 million of
/// degree 0.
pub const MAX_CLOUD_BYTES: usize = 512 << 20;

/// A supported file format.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Format {
    /// Binary little-endian PLY as written by 3DGS trainers.
    Ply,
    /// Niantic SPZ, versions 2 to 4.
    Spz,
    /// antimatter15 `.splat`, 32 bytes per splat with no header.
    Splat,
}

impl Format {
    /// Recognizes PLY and SPZ by their leading bytes. `.splat` has none, so it must be named.
    #[must_use]
    pub fn detect(bytes: &[u8]) -> Option<Self> {
        match bytes {
            [b'p', b'l', b'y', b'\n' | b'\r', ..] => Some(Self::Ply),
            [b'N', b'G', b'S', b'P', ..] | [0x1f, 0x8b, ..] => Some(Self::Spz),
            _ => None,
        }
    }
}

/// A decoded cloud in engine space.
#[derive(Clone, Debug)]
pub struct Decoded {
    /// The splats that passed validation.
    pub cloud: GaussianCloud,
    /// Splats left out because they held non-finite or degenerate values.
    pub skipped: usize,
}

/// Why a file could not be decoded.
#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    /// The leading bytes match no known format.
    #[error("unrecognized splat format; name it explicitly if this is a .splat file")]
    UnknownFormat,
    /// The file ends before the data that its header describes.
    #[error("file is truncated: {0}")]
    Truncated(&'static str),
    /// The file breaks its own format.
    #[error("malformed file: {0}")]
    Malformed(String),
    /// The file is valid but uses something this decoder does not support.
    #[error("unsupported file: {0}")]
    Unsupported(String),
    /// The file claims more splats than fit in [`MAX_CLOUD_BYTES`].
    #[error("file has {0} splats, which need more than {limit} MiB", limit = MAX_CLOUD_BYTES >> 20)]
    TooLarge(usize),
    /// The device has too little memory for the cloud.
    #[error("not enough memory for the splats")]
    OutOfMemory(#[from] TryReserveError),
    /// No splat in the file is usable.
    #[error("file has no valid splats")]
    Empty,
}

/// Decodes `bytes` into engine space.
///
/// `axes` applies to PLY and `.splat`, which do not record an axis convention. SPZ always does.
///
/// # Errors
/// Returns a [`DecodeError`] when the file is truncated, malformed, unsupported or empty.
pub fn decode(bytes: &[u8], format: Option<Format>, axes: SourceAxes) -> Result<Decoded, DecodeError> {
    let format = format.or_else(|| Format::detect(bytes)).ok_or(DecodeError::UnknownFormat)?;
    let mut decoded = match format {
        Format::Ply => ply::decode(bytes)?,
        Format::Spz => spz::decode(bytes)?,
        Format::Splat => splat::decode(bytes)?,
    };
    if decoded.cloud.is_empty() {
        return Err(DecodeError::Empty);
    }
    if format != Format::Spz {
        decoded.cloud.convert_from(axes);
    }
    Ok(decoded)
}

fn check_count(count: usize, sh_degree: u8) -> Result<usize, DecodeError> {
    if GaussianCloud::size_in_bytes(sh_degree, count) > MAX_CLOUD_BYTES {
        return Err(DecodeError::TooLarge(count));
    }
    Ok(count)
}

fn sigmoid(value: f32) -> f32 {
    1.0 / (1.0 + (-value).exp())
}

fn normalized(rotation: [f32; 4]) -> [f32; 4] {
    let norm = rotation.iter().map(|v| v * v).sum::<f32>().sqrt();
    rotation.map(|v| v / norm)
}

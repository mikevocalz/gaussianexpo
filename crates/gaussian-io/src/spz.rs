//! SPZ versions 2 to 4, following <https://github.com/nianticlabs/spz>.

use std::{f32::consts::FRAC_1_SQRT_2, io::Read};

use flate2::read::GzDecoder;
use gaussian_core::{GaussianCloud, GaussianSplat, MAX_SH_DEGREE, sh_rest_coefficients};
use ruzstd::decoding::StreamingDecoder;

use crate::{DecodeError, Decoded, check_count, normalized};

const MAGIC: u32 = 0x5053_474e;
const HEADER: usize = 32;
const TOC_ENTRY: usize = 16;
const MAX_FILE_SH_DEGREE: u8 = 4;
const FLAG_EXTENSIONS: u8 = 0x2;
const MAX_LEGACY_EXTENSIONS: u64 = 1 << 20;
/// `SPZ_ADOBE_coordinate_system`. It changes the stored axes, so it cannot be ignored.
const COORDINATE_SYSTEM_EXTENSION: u32 = 0xADBE_0003;
/// SPZ stores base colour as `0.5 + 0.15 * dc`.
const COLOR_SCALE: f32 = 0.15;

struct Streams {
    count: usize,
    sh_degree: u8,
    fractional_bits: u8,
    positions: Vec<u8>,
    alphas: Vec<u8>,
    colors: Vec<u8>,
    scales: Vec<u8>,
    rotations: Vec<u8>,
    sh: Vec<u8>,
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Decoded, DecodeError> {
    let streams = if bytes.starts_with(&[0x1f, 0x8b]) { read_gzip(bytes)? } else { read_zstd(bytes)? };
    unpack(&streams)
}

/// Byte length of each stream, in file order.
fn stream_sizes(count: usize, sh_degree: u8, rotation_bytes: usize) -> [usize; 6] {
    [9, 1, 3, 3, rotation_bytes, sh_rest_coefficients(sh_degree) * 3].map(|size| size * count)
}

fn check_header(magic: u32, count: u32, sh_degree: u8, fractional_bits: u8) -> Result<usize, DecodeError> {
    if magic != MAGIC {
        return Err(DecodeError::Malformed("SPZ magic number is missing".into()));
    }
    if sh_degree > MAX_FILE_SH_DEGREE {
        return Err(DecodeError::Unsupported(format!("SPZ spherical-harmonic degree {sh_degree}")));
    }
    if fractional_bits > 23 {
        return Err(DecodeError::Malformed(format!("SPZ has {fractional_bits} fractional bits")));
    }
    check_count(count as usize, sh_degree)
}

fn read_gzip(bytes: &[u8]) -> Result<Streams, DecodeError> {
    let mut reader = GzDecoder::new(bytes);
    let mut header = [0; 16];
    reader.read_exact(&mut header).map_err(|_| DecodeError::Truncated("SPZ header"))?;
    let version = u32_at(&header, 4);
    let [sh_degree, fractional_bits, flags] = [header[12], header[13], header[14]];
    let count = check_header(u32_at(&header, 0), u32_at(&header, 8), sh_degree, fractional_bits)?;
    let rotation_bytes = match version {
        2 => 3,
        3 => 4,
        _ => return Err(DecodeError::Unsupported(format!("SPZ version {version} in a gzip stream"))),
    };

    let mut streams = Vec::with_capacity(6);
    for size in stream_sizes(count, sh_degree, rotation_bytes) {
        streams.push(read_exactly(&mut reader, size, "SPZ attributes")?);
    }
    // Reading to the end also makes the gzip reader verify its checksum.
    let mut extensions = Vec::new();
    reader
        .take(MAX_LEGACY_EXTENSIONS)
        .read_to_end(&mut extensions)
        .map_err(|_| DecodeError::Truncated("SPZ trailer"))?;
    if flags & FLAG_EXTENSIONS != 0 {
        check_extensions(&extensions)?;
    }
    Ok(assemble(count, sh_degree, fractional_bits, streams))
}

fn read_zstd(bytes: &[u8]) -> Result<Streams, DecodeError> {
    let header = bytes.get(..HEADER).ok_or(DecodeError::Truncated("SPZ header"))?;
    let version = u32_at(header, 4);
    let [sh_degree, fractional_bits, flags, stream_count] = [header[12], header[13], header[14], header[15]];
    let count = check_header(u32_at(header, 0), u32_at(header, 8), sh_degree, fractional_bits)?;
    if version != 4 {
        return Err(DecodeError::Unsupported(format!("SPZ version {version}")));
    }

    let toc_start = u32_at(header, 16) as usize;
    let extensions = bytes.get(HEADER..toc_start).ok_or(DecodeError::Truncated("SPZ extensions"))?;
    if flags & FLAG_EXTENSIONS != 0 {
        check_extensions(extensions)?;
    }
    let toc = bytes
        .get(toc_start..)
        .and_then(|rest| rest.get(..usize::from(stream_count) * TOC_ENTRY))
        .ok_or(DecodeError::Truncated("SPZ table of contents"))?;
    let mut data = &bytes[toc_start + toc.len()..];

    let sizes = stream_sizes(count, sh_degree, 4);
    let present = sizes.iter().filter(|size| **size > 0).count();
    if usize::from(stream_count) != present {
        return Err(DecodeError::Malformed(format!("SPZ has {stream_count} streams, expected {present}")));
    }
    let mut streams = Vec::with_capacity(6);
    for (entry, size) in toc.as_chunks::<TOC_ENTRY>().0.iter().zip(sizes) {
        if u64_at(entry, 8) != size as u64 {
            return Err(DecodeError::Malformed("SPZ stream size does not match its splat count".into()));
        }
        let (stream, rest) = usize::try_from(u64_at(entry, 0))
            .ok()
            .and_then(|length| data.split_at_checked(length))
            .ok_or(DecodeError::Truncated("SPZ attributes"))?;
        data = rest;
        let mut reader = StreamingDecoder::new(stream)
            .map_err(|error| DecodeError::Malformed(format!("SPZ zstd stream: {error}")))?;
        streams.push(read_exactly(&mut reader, size, "SPZ attributes")?);
    }
    streams.resize(6, Vec::new());
    Ok(assemble(count, sh_degree, fractional_bits, streams))
}

fn assemble(count: usize, sh_degree: u8, fractional_bits: u8, streams: Vec<Vec<u8>>) -> Streams {
    let [positions, alphas, colors, scales, rotations, sh] =
        streams.try_into().expect("callers read six streams");
    Streams { count, sh_degree, fractional_bits, positions, alphas, colors, scales, rotations, sh }
}

/// Reads `size` bytes, growing only as data arrives so a false size cannot force an allocation.
fn read_exactly(reader: &mut impl Read, size: usize, what: &'static str) -> Result<Vec<u8>, DecodeError> {
    let mut bytes = Vec::new();
    reader
        .take(size as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| DecodeError::Malformed(format!("{what}: {error}")))?;
    if bytes.len() == size { Ok(bytes) } else { Err(DecodeError::Truncated(what)) }
}

fn check_extensions(mut records: &[u8]) -> Result<(), DecodeError> {
    while records.len() >= 8 {
        if u32_at(records, 0) == COORDINATE_SYSTEM_EXTENSION {
            return Err(DecodeError::Unsupported("SPZ with a custom coordinate system".into()));
        }
        let length = u32_at(records, 4) as usize;
        records = records[8..].get(length..).ok_or(DecodeError::Truncated("SPZ extensions"))?;
    }
    Ok(())
}

fn unpack(streams: &Streams) -> Result<Decoded, DecodeError> {
    let degree = streams.sh_degree.min(MAX_SH_DEGREE);
    let stored = sh_rest_coefficients(streams.sh_degree) * 3;
    let kept = sh_rest_coefficients(degree) * 3;
    let position_scale = 1.0 / (1_u32 << streams.fractional_bits) as f32;
    let rotation_bytes = streams.rotations.len() / streams.count.max(1);

    let mut cloud = GaussianCloud::try_with_capacity(degree, streams.count)?;
    let mut rest = vec![0.0; kept];
    let mut skipped = 0;
    for i in 0..streams.count {
        let fixed = |axis: usize| {
            let at = i * 9 + axis * 3;
            let bytes = &streams.positions[at..at + 3];
            (i32::from_le_bytes([0, bytes[0], bytes[1], bytes[2]]) >> 8) as f32 * position_scale
        };
        let rotation = &streams.rotations[i * rotation_bytes..][..rotation_bytes];
        for (value, byte) in rest.iter_mut().zip(&streams.sh[i * stored..]) {
            *value = (f32::from(*byte) - 128.0) / 128.0;
        }
        let splat = GaussianSplat {
            position: [fixed(0), fixed(1), fixed(2)],
            scale: [0, 1, 2].map(|axis| (f32::from(streams.scales[i * 3 + axis]) / 16.0 - 10.0).exp()),
            rotation: normalized(match *rotation {
                [a, b, c, d] => smallest_three(u32::from_le_bytes([a, b, c, d])),
                [x, y, z] => first_three([x, y, z]),
                _ => [0.0; 4],
            }),
            opacity: f32::from(streams.alphas[i]) / 255.0,
            color_dc: [0, 1, 2].map(|c| (f32::from(streams.colors[i * 3 + c]) / 255.0 - 0.5) / COLOR_SCALE),
        };
        skipped += usize::from(cloud.push(splat, &rest).is_err());
    }
    Ok(Decoded { cloud, skipped })
}

fn first_three(bytes: [u8; 3]) -> [f32; 4] {
    let [x, y, z] = bytes.map(|v| f32::from(v) / 127.5 - 1.0);
    [x, y, z, (1.0 - x * x - y * y - z * z).max(0.0).sqrt()]
}

fn smallest_three(mut packed: u32) -> [f32; 4] {
    const MAGNITUDE: u32 = (1 << 9) - 1;
    let largest = (packed >> 30) as usize;
    let mut rotation = [0.0; 4];
    let mut sum = 0.0;
    for i in (0..4).rev().filter(|i| *i != largest) {
        let magnitude = FRAC_1_SQRT_2 * (packed & MAGNITUDE) as f32 / MAGNITUDE as f32;
        rotation[i] = if packed & (1 << 9) == 0 { magnitude } else { -magnitude };
        sum += magnitude * magnitude;
        packed >>= 10;
    }
    rotation[largest] = (1.0 - sum).max(0.0).sqrt();
    rotation
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from(u32_at(bytes, at)) | u64::from(u32_at(bytes, at + 4)) << 32
}

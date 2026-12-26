use gaussian_core::{GaussianCloud, GaussianSplat, MAX_SH_DEGREE, sh_rest_coefficients};

use crate::{DecodeError, Decoded, check_count, normalized, sigmoid};

const MAX_HEADER: usize = 64 * 1024;

#[derive(Clone, Copy)]
enum Scalar {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

impl Scalar {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "char" | "int8" => Self::I8,
            "uchar" | "uint8" => Self::U8,
            "short" | "int16" => Self::I16,
            "ushort" | "uint16" => Self::U16,
            "int" | "int32" => Self::I32,
            "uint" | "uint32" => Self::U32,
            "float" | "float32" => Self::F32,
            "double" | "float64" => Self::F64,
            _ => return None,
        })
    }

    const fn size(self) -> usize {
        match self {
            Self::I8 | Self::U8 => 1,
            Self::I16 | Self::U16 => 2,
            Self::I32 | Self::U32 | Self::F32 => 4,
            Self::F64 => 8,
        }
    }
}

struct Property {
    name: String,
    offset: usize,
    scalar: Scalar,
}

#[derive(Default)]
struct Element {
    name: String,
    count: usize,
    stride: usize,
    properties: Vec<Property>,
}

impl Element {
    /// Offset of a property that must be a 32-bit float.
    fn float(&self, name: &str) -> Result<usize, DecodeError> {
        let property = self
            .properties
            .iter()
            .find(|p| p.name == name)
            .ok_or_else(|| DecodeError::Unsupported(format!("PLY has no `{name}` property")))?;
        match property.scalar {
            Scalar::F32 => Ok(property.offset),
            _ => Err(DecodeError::Unsupported(format!("PLY property `{name}` is not a float"))),
        }
    }

    fn floats<const N: usize>(&self, names: [&str; N]) -> Result<[usize; N], DecodeError> {
        let mut offsets = [0; N];
        for (offset, name) in offsets.iter_mut().zip(names) {
            *offset = self.float(name)?;
        }
        Ok(offsets)
    }
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Decoded, DecodeError> {
    let (elements, body) = parse_header(bytes)?;
    let index = elements
        .iter()
        .position(|e| e.name == "vertex")
        .ok_or_else(|| DecodeError::Malformed("PLY has no vertex element".into()))?;
    let vertex = &elements[index];
    if elements.iter().any(|e| e.name == "chunk") {
        return Err(DecodeError::Unsupported("SuperSplat compressed PLY; export it as PLY or SPZ".into()));
    }

    let position = vertex.floats(["x", "y", "z"])?;
    let scale = vertex.floats(["scale_0", "scale_1", "scale_2"])?;
    let rotation = vertex.floats(["rot_1", "rot_2", "rot_3", "rot_0"])?;
    let color_dc = vertex.floats(["f_dc_0", "f_dc_1", "f_dc_2"])?;
    let opacity = vertex.float("opacity")?;

    let rest_count = vertex.properties.iter().filter(|p| p.name.starts_with("f_rest_")).count();
    let file_degree = (0..=4_u8)
        .find(|degree| sh_rest_coefficients(*degree) * 3 == rest_count)
        .ok_or_else(|| DecodeError::Malformed(format!("{rest_count} f_rest properties match no degree")))?;
    let degree = file_degree.min(MAX_SH_DEGREE);
    let per_channel = sh_rest_coefficients(file_degree);
    let mut rest_offsets = Vec::with_capacity(sh_rest_coefficients(degree) * 3);
    for coefficient in 0..sh_rest_coefficients(degree) {
        for channel in 0..3 {
            rest_offsets.push(vertex.float(&format!("f_rest_{}", channel * per_channel + coefficient))?);
        }
    }

    let overflow = || DecodeError::Malformed("PLY element sizes overflow".into());
    let start = elements[..index].iter().try_fold(0_usize, |sum, e| {
        e.count.checked_mul(e.stride).and_then(|size| sum.checked_add(size)).ok_or_else(overflow)
    })?;
    let length = check_count(vertex.count, degree)?.checked_mul(vertex.stride).ok_or_else(overflow)?;
    let records = body
        .get(start..)
        .and_then(|rest| rest.get(..length))
        .ok_or(DecodeError::Truncated("PLY vertex data"))?;

    let mut cloud = GaussianCloud::try_with_capacity(degree, vertex.count)?;
    let mut rest = vec![0.0; rest_offsets.len()];
    let mut skipped = 0;
    for record in records.chunks_exact(vertex.stride) {
        let read = |i: usize| f32::from_le_bytes([record[i], record[i + 1], record[i + 2], record[i + 3]]);
        for (value, offset) in rest.iter_mut().zip(&rest_offsets) {
            *value = read(*offset);
        }
        let splat = GaussianSplat {
            position: position.map(read),
            scale: scale.map(|i| read(i).exp()),
            rotation: normalized(rotation.map(read)),
            opacity: sigmoid(read(opacity)),
            color_dc: color_dc.map(read),
        };
        skipped += usize::from(cloud.push(splat, &rest).is_err());
    }
    Ok(Decoded { cloud, skipped })
}

fn parse_header(bytes: &[u8]) -> Result<(Vec<Element>, &[u8]), DecodeError> {
    const END: &[u8] = b"end_header";
    let malformed = |line: &str| DecodeError::Malformed(format!("PLY header line `{line}`"));

    let window = &bytes[..bytes.len().min(MAX_HEADER)];
    let end = window.windows(END.len()).position(|w| w == END).ok_or(DecodeError::Truncated("PLY header"))?;
    let line_end =
        window[end..].iter().position(|b| *b == b'\n').ok_or(DecodeError::Truncated("PLY header"))?;
    let header = std::str::from_utf8(&window[..end])
        .map_err(|_| DecodeError::Malformed("PLY header is not text".into()))?;

    let mut elements: Vec<Element> = Vec::new();
    let mut has_format = false;
    for line in header.lines().skip(1) {
        let words: Vec<&str> = line.split_ascii_whitespace().collect();
        match words.as_slice() {
            [] | ["comment" | "obj_info", ..] => {}
            ["format", "binary_little_endian", _] => has_format = true,
            ["format", other, ..] => {
                return Err(DecodeError::Unsupported(format!("PLY format `{other}`")));
            }
            ["element", name, count] => elements.push(Element {
                name: (*name).into(),
                count: count.parse().map_err(|_| malformed(line))?,
                ..Element::default()
            }),
            // A list has no fixed size. That only matters if vertex data follows it.
            ["property", "list", ..] => {
                if !elements.iter().any(|e| e.name == "vertex")
                    || elements.last().is_some_and(|e| e.name == "vertex")
                {
                    return Err(DecodeError::Unsupported("PLY list before the vertex data".into()));
                }
            }
            ["property", scalar, name] => {
                let scalar = Scalar::parse(scalar).ok_or_else(|| malformed(line))?;
                let element = elements.last_mut().ok_or_else(|| malformed(line))?;
                element.properties.push(Property { name: (*name).into(), offset: element.stride, scalar });
                element.stride += scalar.size();
            }
            _ => return Err(malformed(line)),
        }
    }
    if !has_format {
        return Err(DecodeError::Malformed("PLY header has no format line".into()));
    }
    Ok((elements, &bytes[end + line_end + 1..]))
}

//! Reader for the `.npz` files that Google publishes.

use std::io::{Read, Seek};

use gaussian_core::glam::{Mat3, Vec3};
use zip::ZipArchive;

use crate::{
    GnmModel, ModelError, Region,
    model::{Component, SkinJoint},
};

struct Array {
    descr: String,
    shape: Vec<usize>,
    data: Vec<u8>,
}

impl Array {
    fn read<R: Read + Seek>(archive: &mut ZipArchive<R>, name: &str) -> Result<Self, ModelError> {
        let malformed = |why: &str| ModelError::Malformed(format!("array `{name}`: {why}"));
        let mut file = archive.by_name(&format!("{name}.npy")).map_err(|e| malformed(&e.to_string()))?;
        let mut bytes = Vec::with_capacity(file.size() as usize);
        file.read_to_end(&mut bytes).map_err(|e| malformed(&e.to_string()))?;

        let start = match bytes.get(..8) {
            Some([0x93, b'N', b'U', b'M', b'P', b'Y', 1, _]) => 10,
            _ => return Err(malformed("not a version 1 .npy file")),
        };
        let length = bytes.get(8..10).map(|b| usize::from(u16::from_le_bytes([b[0], b[1]])));
        let header = length
            .and_then(|length| bytes.get(start..start + length))
            .and_then(|header| std::str::from_utf8(header).ok())
            .ok_or_else(|| malformed("bad header"))?;
        let field = |key: &str| header.split_once(key).map(|(_, rest)| rest);
        if !field("'fortran_order': ").is_some_and(|rest| rest.starts_with("False")) {
            return Err(malformed("not in C order"));
        }
        let descr = field("'descr': '").and_then(|rest| rest.split('\'').next());
        let shape = field("'shape': (").and_then(|rest| rest.split(')').next()).map(|shape| {
            shape
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::parse)
                .collect::<Result<_, _>>()
        });
        let (Some(descr), Some(Ok(shape))) = (descr, shape) else {
            return Err(malformed("bad header"));
        };
        let descr = descr.to_owned();
        bytes.drain(..start + header.len());
        Ok(Self { descr, shape, data: bytes })
    }

    fn words(&self, descr: &str, shape: &[usize]) -> Result<impl Iterator<Item = [u8; 4]>, ModelError> {
        if self.descr != descr
            || self.shape != shape
            || self.data.len() != shape.iter().product::<usize>() * 4
        {
            return Err(ModelError::Malformed(format!(
                "expected {descr} {shape:?}, got {} {:?}",
                self.descr, self.shape
            )));
        }
        Ok(self.data.as_chunks().0.iter().copied())
    }

    fn floats(&self, shape: &[usize]) -> Result<Vec<f32>, ModelError> {
        Ok(self.words("<f4", shape)?.map(f32::from_le_bytes).collect())
    }

    fn ints(&self, shape: &[usize]) -> Result<Vec<i32>, ModelError> {
        Ok(self.words("<i4", shape)?.map(i32::from_le_bytes).collect())
    }

    fn vectors(&self, shape: &[usize]) -> Result<Vec<Vec3>, ModelError> {
        Ok(self.floats(shape)?.as_chunks().0.iter().copied().map(Vec3::from).collect())
    }

    /// `NumPy` `str` arrays are fixed-width UTF-32.
    fn strings(&self) -> Result<Vec<String>, ModelError> {
        let width: usize = self
            .descr
            .strip_prefix("<U")
            .and_then(|width| width.parse().ok())
            .filter(|width| *width > 0)
            .ok_or_else(|| ModelError::Malformed("expected a string array".into()))?;
        Ok(self
            .data
            .chunks_exact(width * 4)
            .map(|text| {
                let codes = text.as_chunks().0.iter().copied().map(u32::from_le_bytes);
                codes.take_while(|c| *c != 0).filter_map(char::from_u32).collect()
            })
            .collect())
    }

    fn components(&self, shape: &[usize; 3]) -> Result<Vec<Component>, ModelError> {
        Ok(self.vectors(shape)?.chunks_exact(shape[1]).map(Component::quantize).collect())
    }
}

/// Reads the weight of every vertex in each named group.
///
/// # Errors
/// Returns an error when the file has no such group.
pub fn read_vertex_groups<const N: usize>(
    reader: impl Read + Seek,
    names: [&str; N],
) -> Result<[Vec<f32>; N], ModelError> {
    let mut archive = ZipArchive::new(reader).map_err(|e| ModelError::Malformed(e.to_string()))?;
    let known = Array::read(&mut archive, "vertex_group_names")?.strings()?;
    let groups = Array::read(&mut archive, "vertex_groups")?;
    let vertices = groups.shape.get(1).copied().unwrap_or_default();
    let weights = groups.floats(&[known.len(), vertices])?;
    let mut result = [const { Vec::new() }; N];
    for (group, name) in result.iter_mut().zip(names) {
        let index = known
            .iter()
            .position(|known| known == name)
            .ok_or_else(|| ModelError::Malformed(format!("no vertex group `{name}`")))?;
        *group = weights[index * vertices..][..vertices].to_vec();
    }
    Ok(result)
}

impl GnmModel {
    /// Reads a GNM Body `.npz` file.
    ///
    /// # Errors
    /// Returns an error when the file is not a GNM Body v4 model.
    pub fn from_npz(reader: impl Read + Seek) -> Result<Self, ModelError> {
        let mut archive = ZipArchive::new(reader).map_err(|e| ModelError::Malformed(e.to_string()))?;
        let mut read = |name: &str| Array::read(&mut archive, name);

        let [version, variant, frame] = [read("version")?, read("variant")?, read("rotation_frame")?]
            .map(|array| array.strings().unwrap_or_default().concat());
        if !version.starts_with("4.") || variant != "body" || frame != "bone_aligned" {
            return Err(ModelError::Unsupported(format!("version {version}, variant {variant}, {frame}")));
        }
        if read("pose_correctives_regressor").is_ok() {
            return Err(ModelError::Unsupported("pose correctives".into()));
        }

        let template = read("template_vertex_positions")?;
        let vertices = template.shape.first().copied().unwrap_or_default();
        if vertices > usize::from(u16::MAX) {
            return Err(ModelError::Unsupported(format!("{vertices} vertices")));
        }
        let joint_names = read("joint_names")?.strings()?;
        let joints = joint_names.len();
        let identities = read("identity_names")?.shape.iter().product();
        let expressions = read("expression_names")?.shape.iter().product();
        let triangles = read("triangles")?;
        let triangle_count = triangles.shape.first().copied().unwrap_or_default();

        let controls = read("deformation_rig/control_joint_indices")?;
        let skin_count = controls.shape.first().copied().unwrap_or_default();
        let drivers = read("deformation_rig/twist_driver_indices")?.ints(&[skin_count])?;
        let fractions = read("deformation_rig/twist_fractions")?.floats(&[skin_count])?;
        let skin_joints = controls
            .ints(&[skin_count])?
            .into_iter()
            .zip(drivers)
            .zip(fractions)
            .map(|((control, driver), twist_fraction)| SkinJoint {
                control: control as u32,
                twist_driver: u32::try_from(driver).ok(),
                twist_fraction,
            })
            .collect();
        let weights = read("deformation_rig/skinning_weights")?.floats(&[skin_count, vertices])?;
        let (influences, skin_indices, skin_weights) = sparse_weights(&weights, skin_count, vertices)?;

        Self {
            template: template.vectors(&[vertices, 3])?,
            regions: vec![Region::Bust; vertices],
            fade: vec![1.0; vertices],
            triangles: triangles
                .ints(&[triangle_count, 3])?
                .as_chunks()
                .0
                .iter()
                .map(|t: &[i32; 3]| t.map(|v| v as u32))
                .collect(),
            identity: read("vertex_identity_basis")?.components(&[identities, vertices, 3])?,
            expression: read("expression_basis")?.components(&[expressions, vertices, 3])?,
            joint_names,
            joint_parents: read("joint_parent_indices")?
                .ints(&[joints])?
                .into_iter()
                .map(|p| p as u32)
                .collect(),
            joint_template: read("template_joint_positions")?.vectors(&[joints, 3])?,
            joint_identity: read("joint_identity_basis")?.vectors(&[identities, joints, 3])?,
            // NumPy stores rows first.
            joint_orientations: read("bone_aligned_template_joint_orientations")?
                .floats(&[joints, 3, 3])?
                .as_chunks()
                .0
                .iter()
                .map(|m| Mat3::from_cols_array(m).transpose())
                .collect(),
            skin_joints,
            influences,
            skin_indices,
            skin_weights,
        }
        .validated()
    }
}

/// Converts a joint-by-vertex matrix to a fixed number of influences per vertex.
fn sparse_weights(
    weights: &[f32],
    joints: usize,
    vertices: usize,
) -> Result<(usize, Vec<u8>, Vec<f32>), ModelError> {
    if joints > usize::from(u8::MAX) {
        return Err(ModelError::Unsupported(format!("{joints} skinning joints")));
    }
    let influencing =
        |vertex: usize| (0..joints).filter(move |joint| weights[joint * vertices + vertex] != 0.0);
    let influences = (0..vertices).map(|vertex| influencing(vertex).count()).max().unwrap_or(0);
    let mut indices = vec![0; vertices * influences];
    let mut values = vec![0.0; vertices * influences];
    for vertex in 0..vertices {
        for (slot, joint) in influencing(vertex).enumerate() {
            indices[vertex * influences + slot] = joint as u8;
            values[vertex * influences + slot] = weights[joint * vertices + vertex];
        }
    }
    Ok((influences, indices, values))
}

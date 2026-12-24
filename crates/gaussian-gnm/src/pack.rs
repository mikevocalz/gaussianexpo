//! `.gnmpack`: a little-endian file that an app can load without a ZIP or `NumPy` reader.

use bytemuck::{AnyBitPattern, NoUninit};
use gaussian_core::glam::Mat3;

use crate::{
    GnmModel, ModelError, Region,
    model::{Component, SkinJoint},
};

const MAGIC: [u8; 4] = *b"GNMP";
const VERSION: u32 = 1;
const NO_DRIVER: u32 = u32::MAX;

impl GnmModel {
    /// Serializes the model.
    #[must_use]
    pub fn to_pack(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        write(&mut out, &[VERSION]);
        write_array(&mut out, &self.template);
        write_array(&mut out, &self.regions.iter().map(|r| *r as u8).collect::<Vec<_>>());
        write_array(&mut out, &self.fade);
        write_array(&mut out, &self.triangles);
        for components in [&self.identity, &self.expression] {
            write(&mut out, &[components.len() as u32]);
            for component in components {
                write(&mut out, &[component.step]);
                write_array(&mut out, &component.vertices);
                write_array(&mut out, &component.offsets);
            }
        }
        write_array(&mut out, self.joint_names.join("\n").as_bytes());
        write_array(&mut out, &self.joint_parents);
        write_array(&mut out, &self.joint_template);
        write_array(&mut out, &self.joint_identity);
        write_array(&mut out, &self.joint_orientations.iter().map(Mat3::to_cols_array).collect::<Vec<_>>());
        write_array(&mut out, &self.skin_joints.iter().map(|j| j.control).collect::<Vec<_>>());
        write_array(
            &mut out,
            &self.skin_joints.iter().map(|j| j.twist_driver.unwrap_or(NO_DRIVER)).collect::<Vec<_>>(),
        );
        write_array(&mut out, &self.skin_joints.iter().map(|j| j.twist_fraction).collect::<Vec<_>>());
        write(&mut out, &[self.influences as u32]);
        write_array(&mut out, &self.skin_indices);
        write_array(&mut out, &self.skin_weights);
        out
    }

    /// Reads a model written by [`to_pack`](Self::to_pack).
    ///
    /// # Errors
    /// Returns an error when the file is truncated, inconsistent or from another version.
    pub fn from_pack(bytes: &[u8]) -> Result<Self, ModelError> {
        let body =
            bytes.strip_prefix(&MAGIC).ok_or_else(|| ModelError::Malformed("not a .gnmpack file".into()))?;
        let mut reader = Reader(body);
        let version: u32 = reader.value()?;
        if version != VERSION {
            return Err(ModelError::Unsupported(format!(".gnmpack version {version}")));
        }
        let template = reader.array()?;
        let regions = reader
            .array::<u8>()?
            .into_iter()
            .map(|region| Region::ALL.get(usize::from(region)).copied())
            .collect::<Option<_>>()
            .ok_or_else(|| ModelError::Malformed("unknown region".into()))?;
        let fade = reader.array()?;
        let triangles = reader.array()?;
        let identity = reader.components()?;
        let expression = reader.components()?;
        let joint_names = String::from_utf8(reader.array()?)
            .map_err(|_| ModelError::Malformed("joint names are not text".into()))?
            .split('\n')
            .map(str::to_owned)
            .collect();
        let joint_parents = reader.array()?;
        let joint_template = reader.array()?;
        let joint_identity = reader.array()?;
        let joint_orientations = reader.array()?.iter().map(Mat3::from_cols_array).collect();
        let controls: Vec<u32> = reader.array()?;
        let drivers: Vec<u32> = reader.array()?;
        let fractions: Vec<f32> = reader.array()?;
        if drivers.len() != controls.len() || fractions.len() != controls.len() {
            return Err(ModelError::Malformed("inconsistent skinning joints".into()));
        }
        let skin_joints = controls
            .into_iter()
            .zip(drivers)
            .zip(fractions)
            .map(|((control, driver), twist_fraction)| SkinJoint {
                control,
                twist_driver: (driver != NO_DRIVER).then_some(driver),
                twist_fraction,
            })
            .collect();
        Self {
            template,
            regions,
            fade,
            triangles,
            identity,
            expression,
            joint_names,
            joint_parents,
            joint_template,
            joint_identity,
            joint_orientations,
            skin_joints,
            influences: reader.value::<u32>()? as usize,
            skin_indices: reader.array()?,
            skin_weights: reader.array()?,
        }
        .validated()
    }
}

fn write<T: NoUninit>(out: &mut Vec<u8>, values: &[T]) {
    out.extend_from_slice(bytemuck::cast_slice(values));
}

fn write_array<T: NoUninit>(out: &mut Vec<u8>, values: &[T]) {
    write(out, &[values.len() as u32]);
    write(out, values);
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, size: usize) -> Result<&[u8], ModelError> {
        let (taken, rest) =
            self.0.split_at_checked(size).ok_or_else(|| ModelError::Malformed("file is truncated".into()))?;
        self.0 = rest;
        Ok(taken)
    }

    fn value<T: AnyBitPattern>(&mut self) -> Result<T, ModelError> {
        Ok(bytemuck::pod_read_unaligned(self.take(size_of::<T>())?))
    }

    fn array<T: AnyBitPattern>(&mut self) -> Result<Vec<T>, ModelError> {
        let size = size_of::<T>();
        let length = (self.value::<u32>()? as usize)
            .checked_mul(size)
            .ok_or_else(|| ModelError::Malformed("array is too large".into()))?;
        Ok(self.take(length)?.chunks_exact(size).map(bytemuck::pod_read_unaligned).collect())
    }

    fn components(&mut self) -> Result<Vec<Component>, ModelError> {
        (0..self.value::<u32>()?)
            .map(|_| Ok(Component { step: self.value()?, vertices: self.array()?, offsets: self.array()? }))
            .collect()
    }
}

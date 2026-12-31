use gaussian_core::glam::{Mat3, Quat, Vec3};

use crate::{ModelError, ParameterError};

/// Part of the persona that a vertex belongs to.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[repr(u8)]
pub enum Region {
    /// Head, neck, shoulders and upper chest.
    Bust = 0,
    /// Left hand, from the wrist.
    LeftHand = 1,
    /// Right hand, from the wrist.
    RightHand = 2,
}

impl Region {
    /// Every region, in index order.
    pub const ALL: [Self; 3] = [Self::Bust, Self::LeftHand, Self::RightHand];
}

/// An input of [`GnmState`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Parameter {
    /// Body and face shape coefficients.
    Identity,
    /// Facial expression coefficients.
    Expression,
    /// A bone-aligned axis-angle triplet per control joint, in radians.
    Rotations,
    /// Root joint offset, in metres.
    Translation,
}

/// Vertex offsets of one shape component. Vertices it does not move are left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Component {
    pub vertices: Vec<u16>,
    /// Offsets in units of `step` metres.
    pub offsets: Vec<[i16; 3]>,
    pub step: f32,
}

impl Component {
    #[cfg(feature = "npz")]
    pub fn quantize(offsets: &[Vec3]) -> Self {
        let largest = offsets.iter().map(|offset| offset.abs().max_element()).fold(0.0, f32::max);
        if largest == 0.0 {
            return Self::default();
        }
        let step = largest / f32::from(i16::MAX);
        let (vertices, offsets) = offsets
            .iter()
            .enumerate()
            .map(|(vertex, offset)| (vertex as u16, offset.to_array().map(|v| (v / step).round() as i16)))
            .filter(|(_, offset)| *offset != [0; 3])
            .unzip();
        Self { vertices, offsets, step }
    }

    fn add_to(&self, vertices: &mut [Vec3], weight: f32) {
        if weight == 0.0 {
            return;
        }
        let weight = weight * self.step;
        for (vertex, offset) in self.vertices.iter().zip(&self.offsets) {
            vertices[usize::from(*vertex)] += Vec3::from(offset.map(f32::from)) * weight;
        }
    }
}

/// One skinning joint. It follows a control joint and may carry part of a joint's twist.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SkinJoint {
    pub control: u32,
    pub twist_driver: Option<u32>,
    pub twist_fraction: f32,
}

/// An immutable GNM model.
#[derive(Clone, Debug, PartialEq)]
pub struct GnmModel {
    pub(crate) template: Vec<Vec3>,
    pub(crate) regions: Vec<Region>,
    pub(crate) fade: Vec<f32>,
    pub(crate) triangles: Vec<[u32; 3]>,
    pub(crate) identity: Vec<Component>,
    pub(crate) expression: Vec<Component>,
    pub(crate) joint_names: Vec<String>,
    pub(crate) joint_parents: Vec<u32>,
    pub(crate) joint_template: Vec<Vec3>,
    /// Identity component, then joint.
    pub(crate) joint_identity: Vec<Vec3>,
    pub(crate) joint_orientations: Vec<Mat3>,
    pub(crate) skin_joints: Vec<SkinJoint>,
    pub(crate) influences: usize,
    /// `influences` entries per vertex.
    pub(crate) skin_indices: Vec<u8>,
    pub(crate) skin_weights: Vec<f32>,
}

impl GnmModel {
    /// Number of mesh vertices.
    #[must_use]
    pub fn vertex_count(&self) -> usize {
        self.template.len()
    }

    /// Mesh triangles as vertex indices.
    #[must_use]
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }

    /// Region of each vertex.
    #[must_use]
    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    /// Opacity of each vertex. Falls to zero where the persona is cropped.
    #[must_use]
    pub fn fade(&self) -> &[f32] {
        &self.fade
    }

    /// Number of identity coefficients.
    #[must_use]
    pub fn identity_len(&self) -> usize {
        self.identity.len()
    }

    /// Number of expression coefficients.
    #[must_use]
    pub fn expression_len(&self) -> usize {
        self.expression.len()
    }

    /// Control joint names, in rotation order.
    #[must_use]
    pub fn joint_names(&self) -> &[String] {
        &self.joint_names
    }

    /// Checks that `values` can be set as `parameter`.
    ///
    /// # Errors
    /// Returns an error when the length is wrong or a value is not finite.
    pub fn check(&self, parameter: Parameter, values: &[f32]) -> Result<(), ParameterError> {
        let (name, expected) = match parameter {
            Parameter::Identity => ("identity", self.identity.len()),
            Parameter::Expression => ("expression", self.expression.len()),
            Parameter::Rotations => ("rotations", self.joint_names.len() * 3),
            Parameter::Translation => ("translation", 3),
        };
        if values.len() != expected {
            return Err(ParameterError::Length { name, expected, actual: values.len() });
        }
        if values.iter().all(|v| v.is_finite()) { Ok(()) } else { Err(ParameterError::NonFinite(name)) }
    }

    /// Fixes the identity and drops its coefficients, which are most of a model's size.
    ///
    /// # Errors
    /// Returns an error when `coefficients` does not fit the model.
    pub fn with_baked_identity(mut self, coefficients: &[f32]) -> Result<Self, ParameterError> {
        let mut state = GnmState::new(&self);
        state.set_identity(&self, coefficients)?;
        self.template = state.neutral;
        self.joint_template = state.joints;
        self.identity.clear();
        self.joint_identity.clear();
        Ok(self)
    }

    /// Checks every index, so that evaluation cannot go out of bounds.
    pub(crate) fn validated(self) -> Result<Self, ModelError> {
        let vertices = self.template.len();
        let joints = self.joint_names.len();
        let checks = [
            ("vertex attributes", self.regions.len() == vertices && self.fade.len() == vertices),
            ("triangles", self.triangles.iter().flatten().all(|v| (*v as usize) < vertices)),
            (
                "shape components",
                self.identity.iter().chain(&self.expression).all(|c| {
                    c.vertices.len() == c.offsets.len()
                        && c.step.is_finite()
                        && c.vertices.iter().all(|v| usize::from(*v) < vertices)
                }),
            ),
            (
                "joints",
                joints > 0
                    && self.joint_template.len() == joints
                    && self.joint_orientations.len() == joints
                    && self.joint_identity.len() == joints * self.identity.len(),
            ),
            (
                "joint parents",
                self.joint_parents.len() == joints
                    && self.joint_parents.iter().enumerate().skip(1).all(|(i, p)| (*p as usize) < i),
            ),
            (
                "skinning joints",
                self.skin_joints.iter().all(|j| {
                    (j.control as usize) < joints && j.twist_driver.is_none_or(|d| (d as usize) < joints)
                }),
            ),
            (
                "skinning weights",
                self.influences > 0
                    && self.skin_indices.len() == vertices * self.influences
                    && self.skin_weights.len() == vertices * self.influences
                    && self.skin_indices.iter().all(|j| usize::from(*j) < self.skin_joints.len()),
            ),
        ];
        match checks.iter().find(|(_, valid)| !valid) {
            Some((what, _)) => Err(ModelError::Malformed(format!("inconsistent {what}"))),
            None => Ok(self),
        }
    }
}

/// Parameters of one person and the mesh they produce.
#[derive(Clone, Debug)]
pub struct GnmState {
    expression: Vec<f32>,
    rotations: Vec<Vec3>,
    translation: Vec3,
    /// Template plus identity. Kept because identity rarely changes.
    neutral: Vec<Vec3>,
    joints: Vec<Vec3>,
    vertices: Vec<Vec3>,
    dirty: bool,
}

impl GnmState {
    /// Creates the template person in the rest pose.
    #[must_use]
    pub fn new(model: &GnmModel) -> Self {
        Self {
            expression: vec![0.0; model.expression_len()],
            rotations: vec![Vec3::ZERO; model.joint_names.len()],
            translation: Vec3::ZERO,
            neutral: model.template.clone(),
            joints: model.joint_template.clone(),
            vertices: model.template.clone(),
            dirty: false,
        }
    }

    /// Sets the body and face shape.
    ///
    /// # Errors
    /// Returns an error when `coefficients` does not fit the model.
    pub fn set_identity(&mut self, model: &GnmModel, coefficients: &[f32]) -> Result<(), ParameterError> {
        model.check(Parameter::Identity, coefficients)?;
        self.neutral.copy_from_slice(&model.template);
        self.joints.copy_from_slice(&model.joint_template);
        let joint_offsets = model.joint_identity.chunks_exact(self.joints.len());
        for ((component, offsets), weight) in model.identity.iter().zip(joint_offsets).zip(coefficients) {
            component.add_to(&mut self.neutral, *weight);
            for (joint, offset) in self.joints.iter_mut().zip(offsets) {
                *joint += *offset * *weight;
            }
        }
        self.dirty = true;
        Ok(())
    }

    /// The facial expression coefficients, one per expression component.
    #[must_use]
    pub fn expression(&self) -> &[f32] {
        &self.expression
    }

    /// Sets the facial expression.
    ///
    /// # Errors
    /// Returns an error when `coefficients` does not fit the model.
    pub fn set_expression(&mut self, model: &GnmModel, coefficients: &[f32]) -> Result<(), ParameterError> {
        model.check(Parameter::Expression, coefficients)?;
        self.dirty |= self.expression != coefficients;
        self.expression.copy_from_slice(coefficients);
        Ok(())
    }

    /// Sets the pose: a bone-aligned axis-angle triplet per control joint, in radians.
    ///
    /// # Errors
    /// Returns an error when `rotations` does not fit the model.
    pub fn set_rotations(&mut self, model: &GnmModel, rotations: &[f32]) -> Result<(), ParameterError> {
        model.check(Parameter::Rotations, rotations)?;
        let rotations: &[Vec3] = bytemuck::cast_slice(rotations);
        self.dirty |= self.rotations != rotations;
        self.rotations.copy_from_slice(rotations);
        Ok(())
    }

    /// Moves the root joint, in metres.
    ///
    /// # Errors
    /// Returns an error when `translation` is not finite.
    pub fn set_translation(&mut self, model: &GnmModel, translation: Vec3) -> Result<(), ParameterError> {
        model.check(Parameter::Translation, &translation.to_array())?;
        self.dirty |= self.translation != translation;
        self.translation = translation;
        Ok(())
    }

    /// Vertices of the current identity with a neutral face, in the rest pose.
    #[must_use]
    pub fn rest_vertices(&self) -> &[Vec3] {
        &self.neutral
    }

    /// Posed vertices from the last [`evaluate`](Self::evaluate).
    #[must_use]
    pub fn vertices(&self) -> &[Vec3] {
        &self.vertices
    }

    /// Recomputes the mesh if a parameter changed. Returns whether it did.
    pub fn evaluate(&mut self, model: &GnmModel) -> bool {
        if !std::mem::take(&mut self.dirty) {
            return false;
        }
        self.vertices.copy_from_slice(&self.neutral);
        for (component, weight) in model.expression.iter().zip(&self.expression) {
            component.add_to(&mut self.vertices, *weight);
        }

        let transforms = self.skin_transforms(model);
        let indices = model.skin_indices.chunks_exact(model.influences);
        let weights = model.skin_weights.chunks_exact(model.influences);
        for ((vertex, indices), weights) in self.vertices.iter_mut().zip(indices).zip(weights) {
            let bind = *vertex;
            *vertex = indices.iter().zip(weights).filter(|(_, weight)| **weight > 0.0).fold(
                Vec3::ZERO,
                |sum, (index, weight)| {
                    let (rotation, translation) = &transforms[usize::from(*index)];
                    sum + (*rotation * bind + *translation) * *weight
                },
            );
        }
        true
    }

    /// Bind-to-world transform of every skinning joint.
    fn skin_transforms(&self, model: &GnmModel) -> Vec<(Mat3, Vec3)> {
        let world_aligned: Vec<Vec3> = self
            .rotations
            .iter()
            .zip(&model.joint_orientations)
            .map(|(rotation, orientation)| *orientation * *rotation)
            .collect();

        let mut controls: Vec<(Mat3, Vec3)> = Vec::with_capacity(self.joints.len());
        for (i, joint) in self.joints.iter().enumerate() {
            let rotation = Mat3::from_quat(Quat::from_scaled_axis(world_aligned[i]));
            controls.push(if i == 0 {
                (rotation, *joint + self.translation)
            } else {
                let parent = model.joint_parents[i] as usize;
                let (parent_rotation, parent_position) = controls[parent];
                (
                    parent_rotation * rotation,
                    parent_rotation * (*joint - self.joints[parent]) + parent_position,
                )
            });
        }

        model
            .skin_joints
            .iter()
            .map(|skin| {
                let control = skin.control as usize;
                let (mut rotation, position) = controls[control];
                if let Some(driver) = skin.twist_driver {
                    // The control joint already carries its own twist in full.
                    let own = if driver == skin.control { 1.0 } else { 0.0 };
                    let axis = model.joint_orientations[control].z_axis;
                    let angle =
                        (skin.twist_fraction - own) * twist_angle(world_aligned[driver as usize], axis);
                    rotation *= Mat3::from_axis_angle(axis.normalize(), angle);
                }
                (rotation, position - rotation * self.joints[control])
            })
            .collect()
    }
}

/// Twist of an axis-angle `rotation` about a unit `axis`, in `[-2 pi, 2 pi]`.
fn twist_angle(rotation: Vec3, axis: Vec3) -> f32 {
    let angle = rotation.length();
    let (sin, cos) = (angle * 0.5).sin_cos();
    let imaginary = if angle > 1e-6 { sin / angle } else { 0.5 };
    2.0 * (imaginary * rotation.dot(axis)).atan2(cos)
}

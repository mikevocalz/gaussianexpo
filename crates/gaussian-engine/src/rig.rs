use std::sync::{Mutex, MutexGuard, PoisonError};

use gaussian_core::glam::Vec3;
use gaussian_gnm::{GnmModel, GnmState, ModelError, Parameter, ParameterError};

/// A GNM model and the parameters that currently drive it.
#[derive(Debug)]
pub struct Rig {
    model: GnmModel,
    /// Held only while values are copied, so setters never wait for an evaluation.
    pending: Mutex<Pending>,
    pose: Mutex<Pose>,
}

/// Values set since the last evaluation.
#[derive(Debug, Default)]
struct Pending {
    identity: Option<Vec<f32>>,
    expression: Option<Vec<f32>>,
    rotations: Option<Vec<f32>>,
    translation: Option<Vec3>,
}

#[derive(Debug)]
pub(crate) struct Pose {
    pub state: GnmState,
    /// Goes up whenever the evaluated mesh changes.
    pub version: u64,
}

impl Rig {
    /// Reads a `.gnmpack` file.
    ///
    /// # Errors
    /// Returns an error when the file is malformed.
    pub fn from_pack(bytes: &[u8]) -> Result<Self, ModelError> {
        let model = GnmModel::from_pack(bytes)?;
        let state = GnmState::new(&model);
        Ok(Self { model, pending: Mutex::default(), pose: Mutex::new(Pose { state, version: 0 }) })
    }

    /// The model behind this rig.
    #[must_use]
    pub fn model(&self) -> &GnmModel {
        &self.model
    }

    fn pending(&self) -> MutexGuard<'_, Pending> {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Locks the pose with its mesh up to date.
    pub(crate) fn evaluated(&self) -> MutexGuard<'_, Pose> {
        let mut pose = self.pose.lock().unwrap_or_else(PoisonError::into_inner);
        let pending = std::mem::take(&mut *self.pending());
        let state = &mut pose.state;
        let applied = [
            pending.identity.map(|values| state.set_identity(&self.model, &values)),
            pending.expression.map(|values| state.set_expression(&self.model, &values)),
            pending.rotations.map(|values| state.set_rotations(&self.model, &values)),
            pending.translation.map(|value| state.set_translation(&self.model, value)),
        ];
        debug_assert!(applied.into_iter().flatten().all(|result| result.is_ok()), "setters check values");
        if pose.state.evaluate(&self.model) {
            pose.version += 1;
        }
        pose
    }

    /// Sets the body and face shape.
    ///
    /// # Errors
    /// Returns an error when `coefficients` does not fit the model.
    pub fn set_identity(&self, coefficients: &[f32]) -> Result<(), ParameterError> {
        self.model.check(Parameter::Identity, coefficients)?;
        self.pending().identity = Some(coefficients.to_vec());
        Ok(())
    }

    /// Sets the facial expression.
    ///
    /// # Errors
    /// Returns an error when `coefficients` does not fit the model.
    pub fn set_expression(&self, coefficients: &[f32]) -> Result<(), ParameterError> {
        self.model.check(Parameter::Expression, coefficients)?;
        self.pending().expression = Some(coefficients.to_vec());
        Ok(())
    }

    /// Sets a bone-aligned axis-angle triplet per joint, in radians.
    ///
    /// # Errors
    /// Returns an error when `rotations` does not fit the model.
    pub fn set_rotations(&self, rotations: &[f32]) -> Result<(), ParameterError> {
        self.model.check(Parameter::Rotations, rotations)?;
        self.pending().rotations = Some(rotations.to_vec());
        Ok(())
    }

    /// Moves the root joint, in metres.
    ///
    /// # Errors
    /// Returns an error when `translation` is not finite.
    pub fn set_translation(&self, translation: Vec3) -> Result<(), ParameterError> {
        self.model.check(Parameter::Translation, &translation.to_array())?;
        self.pending().translation = Some(translation);
        Ok(())
    }
}

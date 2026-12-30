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

    /// Sets the facial expression, joint rotations and root translation together.
    ///
    /// Fields left as `None` keep their last value. The values are checked and copied before the
    /// pending lock is taken, then stored under that one lock, so an evaluation sees either none or
    /// all of a frame.
    ///
    /// # Errors
    /// Returns an error when any field does not fit the model. Nothing is stored in that case.
    pub fn commit_frame(&self, frame: Frame<'_>) -> Result<(), ParameterError> {
        if let Some(expression) = frame.expression {
            self.model.check(Parameter::Expression, expression)?;
        }
        if let Some(rotations) = frame.rotations {
            self.model.check(Parameter::Rotations, rotations)?;
        }
        if let Some(translation) = frame.translation {
            self.model.check(Parameter::Translation, &translation.to_array())?;
        }
        let expression = frame.expression.map(<[f32]>::to_vec);
        let rotations = frame.rotations.map(<[f32]>::to_vec);
        let mut pending = self.pending();
        if expression.is_some() {
            pending.expression = expression;
        }
        if rotations.is_some() {
            pending.rotations = rotations;
        }
        if frame.translation.is_some() {
            pending.translation = frame.translation;
        }
        Ok(())
    }
}

/// One frame of rig parameters for [`Rig::commit_frame`]. `None` keeps the last value.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame<'a> {
    /// One coefficient per expression component.
    pub expression: Option<&'a [f32]>,
    /// A bone-aligned axis-angle triplet per joint, in radians.
    pub rotations: Option<&'a [f32]>,
    /// Root joint offset, in metres.
    pub translation: Option<Vec3>,
}

#[cfg(test)]
mod tests {
    use std::{
        sync::atomic::{AtomicBool, Ordering},
        thread,
    };

    use super::*;

    fn push<T: bytemuck::NoUninit>(out: &mut Vec<u8>, values: &[T]) {
        out.extend_from_slice(bytemuck::cast_slice(values));
    }

    fn push_array<T: bytemuck::NoUninit>(out: &mut Vec<u8>, values: &[T]) {
        push(out, &[u32::try_from(values.len()).unwrap()]);
        push(out, values);
    }

    /// One triangle with one joint. Expression channel 0 moves vertex 0 by +1 m in x.
    fn pack() -> Vec<u8> {
        let mut out = b"GNMP".to_vec();
        push(&mut out, &[1u32]);
        push_array(&mut out, &[[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
        push_array(&mut out, &[0u8; 3]);
        push_array(&mut out, &[1.0f32; 3]);
        push_array(&mut out, &[[0u32, 1, 2]]);
        push(&mut out, &[0u32]);
        push(&mut out, &[1u32]);
        push(&mut out, &[1.0f32]);
        push_array(&mut out, &[0u16]);
        push_array(&mut out, &[[1i16, 0, 0]]);
        push_array(&mut out, b"root");
        push_array(&mut out, &[0u32]);
        push_array(&mut out, &[[0.0f32; 3]]);
        push_array::<[f32; 3]>(&mut out, &[]);
        push_array(&mut out, &[[1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]]);
        push_array(&mut out, &[0u32]);
        push_array(&mut out, &[u32::MAX]);
        push_array(&mut out, &[0.0f32]);
        push(&mut out, &[1u32]);
        push_array(&mut out, &[0u8; 3]);
        push_array(&mut out, &[1.0f32; 3]);
        out
    }

    /// Frame `k` sets expression `k` and translation `(k, 0, 0)`. A reader on another thread must
    /// never evaluate the expression of one frame with the translation of another.
    #[test]
    fn evaluation_never_mixes_two_frames() {
        let rig = Rig::from_pack(&pack()).unwrap();
        let done = AtomicBool::new(false);
        let mut frames_seen = 0;
        thread::scope(|scope| {
            scope.spawn(|| {
                for k in 1..=u16::MAX {
                    let k = f32::from(k);
                    let frame = Frame {
                        expression: Some(&[k]),
                        translation: Some(Vec3::new(k, 0.0, 0.0)),
                        ..Frame::default()
                    };
                    rig.commit_frame(frame).unwrap();
                }
                done.store(true, Ordering::Release);
            });
            while !done.load(Ordering::Acquire) {
                let pose = rig.evaluated();
                let vertices = pose.state.vertices();
                let translation = vertices[1].x - 1.0;
                let expression = vertices[0].x - translation;
                assert!(
                    (expression - translation).abs() < 1e-3,
                    "expression {expression} evaluated with translation {translation}"
                );
                if translation > 0.0 && translation < f32::from(u16::MAX) {
                    frames_seen += 1;
                }
            }
        });
        assert!(frames_seen > 100, "the reader overlapped only {frames_seen} frames");
    }
}

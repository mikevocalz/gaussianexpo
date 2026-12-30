use std::sync::{
    Mutex, MutexGuard, PoisonError,
    atomic::{AtomicU64, Ordering},
};

use gaussian_core::glam::Vec3;
use gaussian_gnm::{GnmModel, GnmState, ModelError, Parameter, ParameterError};

use crate::{
    driver::{DriverError, Input, Options, Solved, Solver},
    idle::Idle,
};

/// Tokens handed to drivers. Never reused, so a disposed driver cannot drive a later one's rig.
static DRIVER_TOKENS: AtomicU64 = AtomicU64::new(1);

/// A GNM model and the parameters that currently drive it.
#[derive(Debug)]
pub struct Rig {
    model: GnmModel,
    /// Held only while values are copied, so setters never wait for an evaluation.
    pending: Mutex<Pending>,
    pose: Mutex<Pose>,
    /// Counts identity changes. Raised after the new identity is stored, so a reader that sees the
    /// old count may already evaluate the new identity, never the reverse.
    identity_version: AtomicU64,
    /// The driver that owns the rig, if any. Locked before `pending`, never while holding it.
    driver: Mutex<Option<Driven>>,
}

#[derive(Debug)]
struct Driven {
    token: u64,
    solver: Solver,
    idle: Option<Idle>,
    /// The time of the last input since creation or reset.
    last: Option<f64>,
}

/// Why a frame was not committed.
#[derive(Debug, thiserror::Error)]
pub enum CommitError {
    /// A value does not fit the model.
    #[error(transparent)]
    Parameter(#[from] ParameterError),
    /// A driver owns the rig.
    #[error("a driver owns this rig: dispose it to commit frames")]
    Owned,
}

/// Values set since the last evaluation.
#[derive(Debug, Default)]
struct Pending {
    identity: Option<Vec<f32>>,
    expression: Option<Vec<f32>>,
    rotations: Option<Vec<f32>>,
    translation: Option<Vec3>,
    /// The latest driver input, with its driver's token. Solved at evaluation.
    input: Option<(u64, Input)>,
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
        Ok(Self {
            model,
            pending: Mutex::default(),
            pose: Mutex::new(Pose { state, version: 0 }),
            identity_version: AtomicU64::new(0),
            driver: Mutex::default(),
        })
    }

    /// The model behind this rig.
    #[must_use]
    pub fn model(&self) -> &GnmModel {
        &self.model
    }

    fn pending(&self) -> MutexGuard<'_, Pending> {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn driver(&self) -> MutexGuard<'_, Option<Driven>> {
        self.driver.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Solves the latest input of the current driver, if it is still the current one.
    fn solve(&self, input: Option<(u64, Input)>) -> Option<Solved> {
        let (token, input) = input?;
        let mut driver = self.driver();
        driver.as_mut().filter(|d| d.token == token).map(|d| d.solver.solve(&input, d.idle.as_mut()))
    }

    /// Locks the pose with its mesh up to date.
    pub(crate) fn evaluated(&self) -> MutexGuard<'_, Pose> {
        let mut pose = self.pose.lock().unwrap_or_else(PoisonError::into_inner);
        let pending = std::mem::take(&mut *self.pending());
        let solved = self.solve(pending.input);
        let state = &mut pose.state;
        let (expression, rotations, translation) = match solved {
            Some(s) => (Some(s.expression), Some(s.rotations), Some(s.translation)),
            None => (pending.expression, pending.rotations, pending.translation),
        };
        let applied = [
            pending.identity.map(|values| state.set_identity(&self.model, &values)),
            expression.map(|values| state.set_expression(&self.model, &values)),
            rotations.map(|values| state.set_rotations(&self.model, &values)),
            translation.map(|value| state.set_translation(&self.model, value)),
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
        self.identity_version.fetch_add(1, Ordering::Release);
        Ok(())
    }

    /// Number of identity changes so far. A binding made at one count is stale at any other.
    #[must_use]
    pub fn identity_version(&self) -> u64 {
        self.identity_version.load(Ordering::Acquire)
    }

    /// Sets the facial expression, joint rotations and root translation together.
    ///
    /// Fields left as `None` keep their last value. The values are checked and copied before the
    /// pending lock is taken, then stored under that one lock, so an evaluation sees either none or
    /// all of a frame.
    ///
    /// # Errors
    /// [`CommitError::Parameter`] when any field does not fit the model, or [`CommitError::Owned`]
    /// while a driver owns the rig. Nothing is stored in either case.
    pub fn commit_frame(&self, frame: Frame<'_>) -> Result<(), CommitError> {
        let driver = self.driver();
        if driver.is_some() {
            return Err(CommitError::Owned);
        }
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

    /// Makes a driver the rig's one writer and returns its token.
    ///
    /// # Errors
    /// [`DriverError::Invalid`] for options that do not fit the model, or [`DriverError::Owned`]
    /// if another driver owns the rig.
    pub fn attach(&self, options: Options) -> Result<u64, DriverError> {
        let solver = Solver::new(&self.model, options)?;
        let mut driver = self.driver();
        if driver.is_some() {
            return Err(DriverError::Owned);
        }
        let token = DRIVER_TOKENS.fetch_add(1, Ordering::Relaxed);
        let idle = solver.idle();
        *driver = Some(Driven { token, solver, idle, last: None });
        Ok(token)
    }

    /// Stores the input of the driver with `token`. The next evaluation solves it.
    ///
    /// # Errors
    /// [`DriverError::Released`] for a detached driver, [`DriverError::Invalid`] for an input that
    /// does not fit, or [`DriverError::TimeRewound`] when its time is below the last one.
    pub fn drive(&self, token: u64, input: Input) -> Result<(), DriverError> {
        let mut guard = self.driver();
        let driver = guard.as_mut().filter(|d| d.token == token).ok_or(DriverError::Released)?;
        driver.solver.check(&input)?;
        if let Some(previous) = driver.last.filter(|&previous| input.time < previous) {
            return Err(DriverError::TimeRewound { previous, time: input.time });
        }
        driver.last = Some(input.time);
        self.pending().input = Some((token, input));
        Ok(())
    }

    /// Returns the rig to neutral and forgets the last time.
    ///
    /// # Errors
    /// [`DriverError::Released`] for a detached driver.
    pub fn reset_driver(&self, token: u64) -> Result<(), DriverError> {
        let mut guard = self.driver();
        let driver = guard.as_mut().filter(|d| d.token == token).ok_or(DriverError::Released)?;
        driver.last = None;
        if let Some(idle) = &mut driver.idle {
            idle.reset();
        }
        let mut pending = self.pending();
        pending.input = None;
        pending.expression = Some(vec![0.0; self.model.expression_len()]);
        pending.rotations = Some(vec![0.0; self.model.joint_names().len() * 3]);
        pending.translation = Some(Vec3::ZERO);
        Ok(())
    }

    /// Gives the rig back to [`commit_frame`](Self::commit_frame). The pose stays where the driver
    /// left it. Other tokens are ignored.
    pub fn detach(&self, token: u64) {
        let mut driver = self.driver();
        if driver.as_ref().is_some_and(|d| d.token == token) {
            *driver = None;
            self.pending().input = None;
        }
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
    use crate::driver::{Face, Pose as DriverPose};

    fn input(time: f64) -> Input {
        Input {
            time,
            face: None,
            gaze: [None, None],
            hands: [None, None],
            pose: None,
            conversation: None,
            look: None,
        }
    }

    /// Vertex 0 moves +1 m in x with expression 0, and every vertex with the translation.
    fn vertex_x(rig: &Rig) -> (f32, f32) {
        let pose = rig.evaluated();
        let vertices = pose.state.vertices();
        (vertices[0].x, vertices[1].x - 1.0)
    }

    #[test]
    fn a_driver_is_the_only_writer_until_it_detaches() {
        let rig = Rig::from_pack(&crate::testing::pack([0; 3])).unwrap();
        let token = rig.attach(Options::default()).unwrap();
        assert!(matches!(rig.attach(Options::default()), Err(DriverError::Owned)));
        assert!(matches!(rig.commit_frame(Frame::default()), Err(CommitError::Owned)));

        let mut frame = input(1.0);
        frame.face = Some(Face { weights: vec![0.5], tracked: None });
        frame.pose =
            Some(DriverPose { translation: Some(Vec3::new(2.0, 0.0, 0.0)), ..DriverPose::default() });
        rig.drive(token, frame).unwrap();
        let (vertex, translation) = vertex_x(&rig);
        assert!((translation - 2.0).abs() < 1e-5 && (vertex - 2.5).abs() < 1e-5, "{vertex} {translation}");

        assert!(matches!(rig.drive(token, input(0.5)), Err(DriverError::TimeRewound { .. })));
        rig.drive(token, input(1.0)).unwrap();
        assert_eq!(vertex_x(&rig), (0.0, 0.0), "omitted inputs mean neutral");

        rig.reset_driver(token).unwrap();
        rig.drive(token, input(0.0)).unwrap();
        rig.detach(token);
        assert!(matches!(rig.drive(token, input(2.0)), Err(DriverError::Released)));
        rig.commit_frame(Frame { expression: Some(&[0.25]), ..Frame::default() }).unwrap();
        assert_eq!(vertex_x(&rig).0, 0.25);
        let next = rig.attach(Options::default()).unwrap();
        assert_ne!(next, token);
        rig.detach(token);
        assert!(
            matches!(rig.commit_frame(Frame::default()), Err(CommitError::Owned)),
            "an old token detaches nothing"
        );
    }

    #[test]
    fn a_detached_driver_input_is_never_solved() {
        let rig = Rig::from_pack(&crate::testing::pack([0; 3])).unwrap();
        let token = rig.attach(Options::default()).unwrap();
        let mut frame = input(0.0);
        frame.face = Some(Face { weights: vec![3.0], tracked: None });
        rig.drive(token, frame).unwrap();
        rig.detach(token);
        assert_eq!(vertex_x(&rig).0, 0.0);
    }

    /// Frame `k` sets expression `k` and translation `(k, 0, 0)`. A reader on another thread must
    /// never evaluate the expression of one frame with the translation of another.
    #[test]
    fn evaluation_never_mixes_two_frames() {
        let rig = Rig::from_pack(&crate::testing::pack([0; 3])).unwrap();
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

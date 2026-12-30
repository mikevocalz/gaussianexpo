//! The one writer of a driven rig. It combines tracked face, speech, gaze, tracked hands and an
//! app pose into one frame, with a fixed precedence per channel (ADR 0003, D10):
//!
//! - Expression: tracked channel, else speech, else zero; then the expression targets are added.
//! - Eyes: gaze, else pose, else rest.
//! - Bound hand joints: tracked hand, else pose, else rest.
//! - Every other joint and the root translation: pose, else rest.

use gaussian_core::glam::{Quat, Vec3};
use gaussian_gnm::GnmModel;

/// Joints in an `OpenXR` hand, in `XrHandJointEXT` order.
pub const XR_HAND_JOINTS: usize = 26;
/// The largest gaze yaw, in radians, either way.
const MAX_EYE_YAW: f32 = 0.42;
/// The largest gaze pitch, in radians, either way.
const MAX_EYE_PITCH: f32 = 0.32;

/// Why a driver call was refused.
#[derive(Debug, thiserror::Error)]
pub enum DriverError {
    /// An option or input has the wrong length, is out of range or is not finite.
    #[error("{0}")]
    Invalid(String),
    /// `time_seconds` went backwards without a reset.
    #[error("time went back from {previous} s to {time} s: call reset after a seek")]
    TimeRewound {
        /// The previous call's time.
        previous: f64,
        /// This call's time.
        time: f64,
    },
    /// Another driver owns the rig.
    #[error("a driver already owns this rig: dispose it first")]
    Owned,
    /// The driver was disposed.
    #[error("the driver was disposed")]
    Released,
}

fn invalid(message: impl Into<String>) -> DriverError {
    DriverError::Invalid(message.into())
}

/// Left or right.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    /// The left hand or eye.
    Left = 0,
    /// The right hand or eye.
    Right = 1,
}

/// Maps one tracked `OpenXR` joint onto one rig joint.
#[derive(Clone, Debug)]
pub struct HandBinding {
    /// The rig joint's name.
    pub joint: String,
    /// The hand.
    pub side: Side,
    /// The tracked joint that drives `joint`, as an `XrHandJointEXT` index.
    pub source: usize,
    /// The tracked joint the rotation is relative to.
    pub parent: usize,
    /// Neutral inverse-parent times child rotation.
    pub rest: Quat,
    /// GNM bone axes in neutral child space.
    pub basis: Quat,
}

/// Baked expression frames, back to back, in rig order.
#[derive(Clone, Debug)]
pub struct SpeechTrack {
    /// The coefficients.
    pub frames: Vec<f32>,
    /// Frames per second.
    pub frames_per_second: f64,
}

/// Everything a driver is created with.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Speech motion sampled at each input's time.
    pub speech: Option<SpeechTrack>,
    /// Calibration for tracked hands.
    pub hands: Vec<HandBinding>,
    /// Expression deltas from neutral, in rig order, blended by [`Pose::weights`].
    pub targets: Vec<Vec<f32>>,
}

/// Tracked face weights in rig order.
#[derive(Clone, Debug)]
pub struct Face {
    /// One weight per expression channel.
    pub weights: Vec<f32>,
    /// One flag per channel. `None` means every channel is tracked.
    pub tracked: Option<Vec<bool>>,
}

/// One eye's direction in avatar-local radians. Positive yaw turns +Z toward +X; positive pitch
/// looks up.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    /// Yaw.
    pub yaw: f32,
    /// Pitch.
    pub pitch: f32,
}

/// One tracked hand.
#[derive(Clone, Debug)]
pub struct Hand {
    /// One orientation per `OpenXR` joint.
    pub orientations: Vec<Quat>,
    /// One flag per `OpenXR` joint.
    pub valid: Vec<bool>,
}

/// The app's pose.
#[derive(Clone, Debug, Default)]
pub struct Pose {
    /// An axis-angle triplet per joint.
    pub rotations: Option<Vec<f32>>,
    /// The root joint's position.
    pub translation: Option<Vec3>,
    /// One weight from 0 to 1 per expression target.
    pub weights: Option<Vec<f32>>,
}

/// Everything the driver knows at one instant. `None` means not tracked now.
#[derive(Clone, Debug)]
pub struct Input {
    /// Seconds on the speech clock.
    pub time: f64,
    /// Tracked face.
    pub face: Option<Face>,
    /// Gaze, indexed by [`Side`].
    pub gaze: [Option<Eye>; 2],
    /// Tracked hands, indexed by [`Side`].
    pub hands: [Option<Hand>; 2],
    /// The app's pose.
    pub pose: Option<Pose>,
}

/// One solved frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Solved {
    /// One coefficient per expression channel.
    pub expression: Vec<f32>,
    /// An axis-angle triplet per joint.
    pub rotations: Vec<f32>,
    /// The root joint's position.
    pub translation: Vec3,
}

#[derive(Debug)]
struct Binding {
    offset: usize,
    side: Side,
    source: usize,
    parent: usize,
    rest_inverse: Quat,
    basis: Quat,
}

/// Options checked against one model, ready to solve frames.
#[derive(Debug)]
pub struct Solver {
    expressions: usize,
    joints: usize,
    speech: Option<SpeechTrack>,
    /// Non-zero entries of each target.
    targets: Vec<Vec<(usize, f32)>>,
    bindings: Vec<Binding>,
    /// Rotation offsets of the eye joints, indexed by [`Side`].
    eyes: [Option<usize>; 2],
}

fn finite(values: &[f32], name: &str) -> Result<(), DriverError> {
    match values.iter().position(|v| !v.is_finite()) {
        Some(i) => Err(invalid(format!("{name}[{i}] is not finite"))),
        None => Ok(()),
    }
}

fn length<T>(values: &[T], expected: usize, name: &str) -> Result<(), DriverError> {
    if values.len() == expected {
        Ok(())
    } else {
        Err(invalid(format!("{name} has {} values, expected {expected}", values.len())))
    }
}

fn unit(q: Quat, name: &str) -> Result<Quat, DriverError> {
    let norm = q.length();
    if norm.is_finite() && norm > 1e-6 {
        Ok(q / norm)
    } else {
        Err(invalid(format!("{name} is not a rotation")))
    }
}

/// The shortest axis-angle vector of `q`.
fn axis_angle(q: Quat) -> Vec3 {
    let q = if q.w < 0.0 { -q } else { q };
    q.to_scaled_axis()
}

impl Solver {
    /// Checks `options` against `model`.
    ///
    /// # Errors
    /// [`DriverError::Invalid`] naming the first bad option.
    pub fn new(model: &GnmModel, options: Options) -> Result<Self, DriverError> {
        let expressions = model.expression_len();
        let names = model.joint_names();
        let find = |name: &str| {
            let mut matches = names.iter().enumerate().filter(|(_, n)| n.as_str() == name);
            match (matches.next(), matches.next()) {
                (Some((i, _)), None) => Some(i * 3),
                _ => None,
            }
        };
        if let Some(speech) = &options.speech {
            let fps = speech.frames_per_second;
            if !(fps.is_finite() && fps > 0.0) {
                return Err(invalid(format!("speechTrack.framesPerSecond must be positive, not {fps}")));
            }
            if speech.frames.is_empty() || speech.frames.len() % expressions != 0 {
                return Err(invalid(format!(
                    "speechTrack.frames has {} floats, not whole frames of {expressions}",
                    speech.frames.len()
                )));
            }
            finite(&speech.frames, "speechTrack.frames")?;
        }
        let targets = options
            .targets
            .iter()
            .enumerate()
            .map(|(k, delta)| {
                let name = format!("expressionTargets[{k}].delta");
                length(delta, expressions, &name)?;
                finite(delta, &name)?;
                Ok(delta.iter().copied().enumerate().filter(|&(_, d)| d != 0.0).collect())
            })
            .collect::<Result<_, DriverError>>()?;
        let eyes = [find("left_eye"), find("right_eye")];
        let mut used: Vec<usize> = eyes.iter().flatten().copied().collect();
        let bindings = options
            .hands
            .iter()
            .map(|b| {
                let offset = find(&b.joint).ok_or_else(|| {
                    invalid(format!("handBindings: the rig has no single joint {}", b.joint))
                })?;
                if used.contains(&offset) {
                    return Err(invalid(format!(
                        "handBindings: joint {} is bound twice or is an eye",
                        b.joint
                    )));
                }
                if b.source >= XR_HAND_JOINTS || b.parent >= XR_HAND_JOINTS || b.source == b.parent {
                    return Err(invalid(format!(
                        "handBindings: {} needs two different `OpenXR` joints",
                        b.joint
                    )));
                }
                used.push(offset);
                Ok(Binding {
                    offset,
                    side: b.side,
                    source: b.source,
                    parent: b.parent,
                    rest_inverse: unit(b.rest, "handBindings rest")?.inverse(),
                    basis: unit(b.basis, "handBindings basis")?,
                })
            })
            .collect::<Result<_, DriverError>>()?;
        Ok(Self { expressions, joints: names.len(), speech: options.speech, targets, bindings, eyes })
    }

    /// Checks an input before it is stored, so that solving cannot fail.
    ///
    /// # Errors
    /// [`DriverError::Invalid`] naming the first bad field.
    pub fn check(&self, input: &Input) -> Result<(), DriverError> {
        if !(input.time.is_finite() && input.time >= 0.0) {
            return Err(invalid(format!("timeSeconds must be finite and not negative, not {}", input.time)));
        }
        if let Some(face) = &input.face {
            length(&face.weights, self.expressions, "face.weights")?;
            finite(&face.weights, "face.weights")?;
            if let Some(tracked) = &face.tracked {
                length(tracked, self.expressions, "face.trackedChannels")?;
            }
        }
        for (eye, name) in input.gaze.iter().zip(["gaze.left", "gaze.right"]) {
            if let Some(eye) = eye
                && !(eye.yaw.is_finite() && eye.pitch.is_finite())
            {
                return Err(invalid(format!("{name} must be finite")));
            }
        }
        if input.gaze.iter().any(Option::is_some) && self.eyes.iter().any(Option::is_none) {
            return Err(invalid("gaze needs single left_eye and right_eye joints"));
        }
        for (side, (hand, name)) in input.hands.iter().zip(["hands.left", "hands.right"]).enumerate() {
            let Some(hand) = hand else { continue };
            if !self.bindings.iter().any(|b| b.side as usize == side) {
                return Err(invalid(format!("{name} needs handBindings for that side")));
            }
            length(&hand.orientations, XR_HAND_JOINTS, &format!("{name}.orientations"))?;
            length(&hand.valid, XR_HAND_JOINTS, &format!("{name}.orientationValid"))?;
            for (joint, q) in hand.orientations.iter().enumerate() {
                if hand.valid[joint] {
                    unit(*q, &format!("{name}.orientations[{joint}]"))?;
                }
            }
        }
        if let Some(pose) = &input.pose {
            if let Some(rotations) = &pose.rotations {
                length(rotations, self.joints * 3, "pose.rotations")?;
                finite(rotations, "pose.rotations")?;
            }
            if let Some(t) = pose.translation {
                finite(&t.to_array(), "pose.translation")?;
            }
            if let Some(weights) = &pose.weights {
                length(weights, self.targets.len(), "pose.expressionWeights")?;
                if let Some(i) = weights.iter().position(|w| !(0.0..=1.0).contains(w)) {
                    return Err(invalid(format!("pose.expressionWeights[{i}] must be from 0 to 1")));
                }
            }
        }
        Ok(())
    }

    /// The frame for a checked input.
    #[must_use]
    pub fn solve(&self, input: &Input) -> Solved {
        let speech = self.speech.as_ref().and_then(|track| {
            let index = (input.time * track.frames_per_second + 1e-9).floor() as usize;
            track.frames.chunks_exact(self.expressions).nth(index)
        });
        let mut expression: Vec<f32> = (0..self.expressions)
            .map(|i| match &input.face {
                Some(face) if face.tracked.as_ref().is_none_or(|t| t[i]) => face.weights[i],
                _ => speech.map_or(0.0, |frame| frame[i]),
            })
            .collect();
        let pose = input.pose.as_ref();
        if let Some(weights) = pose.and_then(|p| p.weights.as_ref()) {
            for (target, &weight) in self.targets.iter().zip(weights) {
                for &(i, delta) in target {
                    expression[i] += weight * delta;
                }
            }
        }

        let mut rotations =
            pose.and_then(|p| p.rotations.clone()).unwrap_or_else(|| vec![0.0; self.joints * 3]);
        let mut write = |offset: usize, v: Vec3| rotations[offset..offset + 3].copy_from_slice(&v.to_array());
        for (eye, offset) in input.gaze.iter().zip(self.eyes) {
            if let (Some(eye), Some(offset)) = (eye, offset) {
                let yaw = eye.yaw.clamp(-MAX_EYE_YAW, MAX_EYE_YAW);
                let pitch = eye.pitch.clamp(-MAX_EYE_PITCH, MAX_EYE_PITCH);
                write(offset, axis_angle(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch)));
            }
        }
        for b in &self.bindings {
            let Some(hand) = &input.hands[b.side as usize] else { continue };
            if !(hand.valid[b.source] && hand.valid[b.parent]) {
                continue;
            }
            let parent = hand.orientations[b.parent].normalize();
            let child = hand.orientations[b.source].normalize();
            let delta = b.rest_inverse * (parent.inverse() * child);
            write(b.offset, axis_angle(b.basis.inverse() * delta * b.basis));
        }

        let translation = pose.and_then(|p| p.translation).unwrap_or(Vec3::ZERO);
        Solved { expression, rotations, translation }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::named_rig_pack;

    const JOINTS: [&str; 5] = ["root", "head", "left_eye", "right_eye", "left_index"];

    fn model() -> GnmModel {
        GnmModel::from_pack(&named_rig_pack([0; 3], 4, &JOINTS)).unwrap()
    }

    fn input(time: f64) -> Input {
        Input { time, face: None, gaze: [None, None], hands: [None, None], pose: None }
    }

    fn close(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    fn binding(source: usize, parent: usize) -> HandBinding {
        HandBinding {
            joint: "left_index".into(),
            side: Side::Left,
            source,
            parent,
            rest: Quat::IDENTITY,
            basis: Quat::IDENTITY,
        }
    }

    #[test]
    fn tracked_channels_win_over_speech_then_neutral() {
        let speech =
            SpeechTrack { frames: vec![0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8], frames_per_second: 10.0 };
        let solver = Solver::new(&model(), Options { speech: Some(speech), ..Options::default() }).unwrap();
        assert!(close(&solver.solve(&input(0.05)).expression, &[0.1, 0.2, 0.3, 0.4]));
        assert!(close(&solver.solve(&input(0.1)).expression, &[0.5, 0.6, 0.7, 0.8]));
        assert!(close(&solver.solve(&input(0.2)).expression, &[0.0; 4]), "after the track ends");

        let mut tracked = input(0.0);
        tracked.face =
            Some(Face { weights: vec![0.9, 0.0, 0.9, 0.9], tracked: Some(vec![true, true, false, false]) });
        assert!(close(&solver.solve(&tracked).expression, &[0.9, 0.0, 0.3, 0.4]), "a tracked zero wins");
        tracked.face.as_mut().unwrap().tracked = None;
        assert!(close(&solver.solve(&tracked).expression, &[0.9, 0.0, 0.9, 0.9]));
    }

    #[test]
    fn expression_targets_add_below_tracking_and_speech() {
        let options = Options {
            targets: vec![vec![1.0, 0.0, 0.0, -1.0], vec![0.0, 2.0, 0.0, 0.0]],
            ..Options::default()
        };
        let solver = Solver::new(&model(), options).unwrap();
        let mut frame = input(0.0);
        frame.pose = Some(Pose { weights: Some(vec![0.5, 0.25]), ..Pose::default() });
        assert!(close(&solver.solve(&frame).expression, &[0.5, 0.5, 0.0, -0.5]));
        frame.face = Some(Face { weights: vec![0.2; 4], tracked: None });
        assert!(close(&solver.solve(&frame).expression, &[0.7, 0.7, 0.2, -0.3]));
        frame.pose.as_mut().unwrap().weights = Some(vec![1.5, 0.0]);
        assert!(
            matches!(solver.check(&frame), Err(DriverError::Invalid(m)) if m.contains("expressionWeights[0]"))
        );
    }

    #[test]
    fn gaze_overrides_the_pose_for_each_eye() {
        let solver = Solver::new(&model(), Options::default()).unwrap();
        let mut frame = input(0.0);
        let pose: Vec<f32> = (0..15).map(|i| i as f32 * 0.01).collect();
        frame.pose = Some(Pose { rotations: Some(pose.clone()), translation: Some(Vec3::X), weights: None });
        frame.gaze[Side::Left as usize] = Some(Eye { yaw: 0.2, pitch: 0.0 });
        frame.gaze[Side::Right as usize] = None;
        let solved = solver.solve(&frame);
        assert!(close(&solved.rotations[6..9], &[0.0, 0.2, 0.0]), "{:?}", &solved.rotations[6..9]);
        assert!(close(&solved.rotations[9..12], &pose[9..12]), "an omitted eye keeps the pose");
        assert!(close(&solved.rotations[..6], &pose[..6]));
        assert_eq!(solved.translation, Vec3::X);

        frame.gaze[Side::Left as usize] = Some(Eye { yaw: 0.0, pitch: 1.0 });
        let solved = solver.solve(&frame);
        assert!(close(&solved.rotations[6..9], &[-MAX_EYE_PITCH, 0.0, 0.0]), "looking up is clamped");
    }

    #[test]
    fn tracked_hands_drive_bound_joints() {
        let solver =
            Solver::new(&model(), Options { hands: vec![binding(7, 6)], ..Options::default() }).unwrap();
        let mut orientations = vec![Quat::IDENTITY; XR_HAND_JOINTS];
        orientations[6] = Quat::from_rotation_z(0.3);
        orientations[7] = Quat::from_rotation_z(0.3) * Quat::from_rotation_x(0.5);
        let mut valid = vec![true; XR_HAND_JOINTS];
        let mut frame = input(0.0);
        frame.hands[Side::Left as usize] =
            Some(Hand { orientations: orientations.clone(), valid: valid.clone() });
        assert!(close(&solver.solve(&frame).rotations[12..15], &[0.5, 0.0, 0.0]));

        valid[6] = false;
        frame.pose = Some(Pose { rotations: Some(vec![0.25; 15]), ..Pose::default() });
        frame.hands[Side::Left as usize] = Some(Hand { orientations, valid });
        assert!(
            close(&solver.solve(&frame).rotations[12..15], &[0.25; 3]),
            "an invalid joint keeps the pose"
        );

        frame.hands = [None, frame.hands[0].take()];
        assert!(
            matches!(solver.check(&frame), Err(DriverError::Invalid(m)) if m.contains("hands.right needs"))
        );
    }

    #[test]
    fn options_and_inputs_are_checked() {
        let m = model();
        let bad = |options: Options| match Solver::new(&m, options) {
            Err(DriverError::Invalid(message)) => message,
            other => panic!("expected invalid options, got {other:?}"),
        };
        let speech = |frames: Vec<f32>, fps: f64| Options {
            speech: Some(SpeechTrack { frames, frames_per_second: fps }),
            ..Options::default()
        };
        assert!(bad(speech(vec![0.0; 5], 30.0)).contains("whole frames of 4"));
        assert!(bad(speech(vec![0.0; 4], 0.0)).contains("framesPerSecond"));
        assert!(bad(speech(vec![f32::NAN, 0.0, 0.0, 0.0], 30.0)).contains("not finite"));
        assert!(bad(Options { targets: vec![vec![0.0; 3]], ..Options::default() }).contains("expected 4"));
        let hands = |b: HandBinding| Options { hands: vec![b], ..Options::default() };
        assert!(bad(hands(HandBinding { joint: "left_eye".into(), ..binding(7, 6) })).contains("is an eye"));
        assert!(
            bad(hands(HandBinding { joint: "tail".into(), ..binding(7, 6) }))
                .contains("no single joint tail")
        );
        assert!(bad(hands(binding(7, 7))).contains("two different"));
        assert!(bad(hands(binding(26, 6))).contains("two different"));

        let solver = Solver::new(&m, Options::default()).unwrap();
        let rejects = |frame: Input, needle: &str| {
            assert!(
                matches!(solver.check(&frame), Err(DriverError::Invalid(m)) if m.contains(needle)),
                "{needle}"
            );
        };
        rejects(input(-1.0), "timeSeconds");
        rejects(input(f64::NAN), "timeSeconds");
        let mut frame = input(0.0);
        frame.face = Some(Face { weights: vec![0.0; 3], tracked: None });
        rejects(frame.clone(), "face.weights has 3");
        frame.face = Some(Face { weights: vec![0.0; 4], tracked: Some(vec![true; 2]) });
        rejects(frame.clone(), "face.trackedChannels");
        frame.face = None;
        frame.pose = Some(Pose { rotations: Some(vec![0.0; 3]), ..Pose::default() });
        rejects(frame.clone(), "pose.rotations");
        frame.pose = None;
        frame.gaze[0] = Some(Eye { yaw: f32::INFINITY, pitch: 0.0 });
        rejects(frame, "gaze.left");
    }
}

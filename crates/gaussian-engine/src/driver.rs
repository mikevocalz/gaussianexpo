//! The one writer of a driven rig. It combines tracked face, speech, gaze, tracked hands and an
//! app pose into one frame, with a fixed precedence per channel (ADR 0003, D10):
//!
//! - Expression: tracked channel, else speech, else zero; then the expression targets are added.
//! - Eyes: gaze, else pose, else rest.
//! - Bound hand joints: tracked hand, else pose, else rest.
//! - Every other joint and the root translation: pose, else rest.
//!
//! With idle motion on, idle expression signals merge by maximum under tracked channels, and idle
//! rotations compose onto every joint that no tracking drives.

use gaussian_core::glam::{Quat, Vec3};
use gaussian_gnm::GnmModel;

pub use crate::idle::Conversation;
use crate::idle::{CHANNELS, Context, Idle, OPENXR, Signal};

/// Joints in an `OpenXR` hand, in `XrHandJointEXT` order.
pub const XR_HAND_JOINTS: usize = 26;
/// The largest gaze yaw, in radians, either way.
const MAX_EYE_YAW: f32 = 0.42;
/// The largest gaze pitch, in radians, either way.
const MAX_EYE_PITCH: f32 = 0.32;
/// The latest `timeSeconds`: one week. Past it, idle motion could no longer step time forward.
pub const MAX_TIME_SECONDS: f64 = 604_800.0;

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
    pub targets: Vec<Target>,
    /// Idle motion, if on.
    pub idle: Option<IdleSetup>,
}

/// A named expression delta from neutral.
#[derive(Clone, Debug)]
pub struct Target {
    /// Idle motion drives targets named after `OpenXR` channels, such as `eyes_closed_l`.
    pub name: String,
    /// One coefficient per expression channel.
    pub delta: Vec<f32>,
}

/// How idle motion is generated.
#[derive(Clone, Copy, Debug)]
pub struct IdleSetup {
    /// Seeds every idle choice.
    pub seed: u64,
    /// Whether the rig's expression channels are the 68 `OpenXR` channels in order (`head-v4`).
    pub openxr_face: bool,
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
    /// Shapes idle motion. `None` means speaking while the speech track is voiced.
    pub conversation: Option<Conversation>,
    /// Where idle gaze rests. `None` means straight ahead.
    pub look: Option<Eye>,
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

/// Where idle expression signals go.
#[derive(Clone, Copy, Debug)]
enum Write {
    Channel(usize),
    Target(usize),
}

/// Idle motion resolved against one rig.
#[derive(Debug)]
struct IdleRig {
    seed: u64,
    writes: Vec<(Signal, Write, f32)>,
    head: Option<usize>,
    neck: Option<usize>,
    arms: [Option<usize>; 2],
    elbows: [Option<usize>; 2],
    hands: [Option<usize>; 2],
    fingers: Vec<usize>,
    /// Whether each speech frame is voiced.
    voiced: Vec<bool>,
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
    idle: Option<IdleRig>,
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
            if expressions == 0 {
                return Err(invalid(
                    "speechTrack needs a rig with expression channels, and this one has no expression channels",
                ));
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
            .map(|(k, target)| {
                let name = format!("expressionTargets[{k}].delta");
                length(&target.delta, expressions, &name)?;
                finite(&target.delta, &name)?;
                Ok(target.delta.iter().copied().enumerate().filter(|&(_, d)| d != 0.0).collect())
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
        let idle = options.idle.map(|setup| idle_rig(model, &options, setup, &find, &used)).transpose()?;
        Ok(Self { expressions, joints: names.len(), speech: options.speech, targets, bindings, eyes, idle })
    }

    /// A fresh idle generator for this solver's options, if idle motion is on.
    #[must_use]
    pub(crate) fn idle(&self) -> Option<Idle> {
        self.idle.as_ref().map(|rig| Idle::new(rig.seed))
    }

    /// Checks an input before it is stored, so that solving cannot fail.
    ///
    /// # Errors
    /// [`DriverError::Invalid`] naming the first bad field.
    pub fn check(&self, input: &Input) -> Result<(), DriverError> {
        if !(0.0..=MAX_TIME_SECONDS).contains(&input.time) {
            return Err(invalid(format!(
                "timeSeconds must be from 0 to {MAX_TIME_SECONDS}, not {}",
                input.time
            )));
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
        if let Some(look) = input.look
            && !(look.yaw.is_finite() && look.pitch.is_finite())
        {
            return Err(invalid("lookDirection must be finite"));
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

    /// The frame for a checked input. `idle` must come from [`Solver::idle`] and is advanced to
    /// the input's time.
    #[must_use]
    pub(crate) fn solve(&self, input: &Input, idle: Option<&mut Idle>) -> Solved {
        let frame_index =
            self.speech.as_ref().map(|track| (input.time * track.frames_per_second + 1e-9).floor() as usize);
        let speech = self
            .speech
            .as_ref()
            .zip(frame_index)
            .and_then(|(track, index)| track.frames.chunks_exact(self.expressions).nth(index));
        let tracked =
            |i: usize| input.face.as_ref().is_some_and(|face| face.tracked.as_ref().is_none_or(|t| t[i]));
        let mut expression: Vec<f32> = (0..self.expressions)
            .map(|i| match &input.face {
                Some(face) if tracked(i) => face.weights[i],
                _ => speech.map_or(0.0, |frame| frame[i]),
            })
            .collect();
        let pose = input.pose.as_ref();
        let mut weights =
            pose.and_then(|p| p.weights.clone()).unwrap_or_else(|| vec![0.0; self.targets.len()]);
        let idle = self
            .idle
            .as_ref()
            .zip(idle)
            .map(|(rig, idle)| (rig, idle.sample(input.time, self.context(rig, input, frame_index))));
        if let Some((rig, frame)) = &idle {
            for &(signal, write, gain) in &rig.writes {
                let value = gain * frame.signals[signal as usize];
                match write {
                    Write::Channel(i) if !tracked(i) => expression[i] = expression[i].max(value),
                    Write::Channel(_) => {}
                    Write::Target(k) => weights[k] = weights[k].max(value),
                }
            }
        }
        for (target, &weight) in self.targets.iter().zip(&weights) {
            for &(i, delta) in target {
                expression[i] += weight * delta;
            }
        }

        let mut rotations =
            pose.and_then(|p| p.rotations.clone()).unwrap_or_else(|| vec![0.0; self.joints * 3]);
        let mut driven = Vec::new();
        let mut write = |offset: usize, v: Vec3| {
            rotations[offset..offset + 3].copy_from_slice(&v.to_array());
            driven.push(offset);
        };
        for (eye, offset) in input.gaze.iter().zip(self.eyes) {
            if let (Some(eye), Some(offset)) = (eye, offset) {
                write(offset, axis_angle(gaze(eye.yaw, eye.pitch)));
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

        let mut translation = pose.and_then(|p| p.translation).unwrap_or(Vec3::ZERO);
        if let Some((rig, frame)) = idle {
            let mut add = |offset: Option<usize>, rotation: Quat| {
                if let Some(offset) = offset.filter(|offset| !driven.contains(offset)) {
                    let base = Quat::from_scaled_axis(Vec3::from_slice(&rotations[offset..offset + 3]));
                    rotations[offset..offset + 3].copy_from_slice(&axis_angle(base * rotation).to_array());
                }
            };
            let scaled = |v: [f32; 3]| Quat::from_scaled_axis(Vec3::from_array(v));
            for offset in self.eyes {
                add(offset, gaze(frame.eyes[0], frame.eyes[1]));
            }
            add(rig.head, scaled(frame.head));
            add(rig.neck, scaled(frame.neck));
            for side in 0..2 {
                add(rig.arms[side], scaled(frame.arms[side]));
                add(rig.elbows[side], scaled(frame.elbows[side]));
                add(rig.hands[side], scaled(frame.hands[side]));
            }
            for &offset in &rig.fingers {
                add(Some(offset), scaled(frame.fingers));
            }
            translation += Vec3::from_array(frame.translation);
        }
        Solved { expression, rotations, translation }
    }

    fn context(&self, rig: &IdleRig, input: &Input, frame: Option<usize>) -> Context {
        let voiced_at = |index: usize| rig.voiced.get(index).copied().unwrap_or(false);
        let fps = self.speech.as_ref().map_or(1.0, |track| track.frames_per_second);
        let window = (0.5 * fps).ceil() as usize;
        let (voiced, onset_in, near_speech) = frame.map_or((false, None, false), |index| {
            let voiced = voiced_at(index);
            let onset = (!voiced)
                .then(|| (index.saturating_add(1)..=index.saturating_add(window)).find(|&i| voiced_at(i)))
                .flatten()
                .map(|i| i as f64 / fps - input.time);
            let near = (index.saturating_sub(window)..=index.saturating_add(window)).any(voiced_at);
            (voiced, onset, near)
        });
        let conversation = input.conversation.unwrap_or(if near_speech {
            Conversation::Speaking
        } else {
            Conversation::Listening
        });
        let look = input.look.map_or([0.0; 2], |eye| [eye.yaw, eye.pitch]);
        Context { conversation, voiced, onset_in, look }
    }
}

/// Resolves idle motion against a rig: which channels or targets it writes and which joints it moves.
fn idle_rig(
    model: &GnmModel,
    options: &Options,
    setup: IdleSetup,
    find: &impl Fn(&str) -> Option<usize>,
    used: &[usize],
) -> Result<IdleRig, DriverError> {
    let expressions = model.expression_len();
    let names = model.joint_names();
    if setup.openxr_face && expressions != OPENXR.len() {
        return Err(invalid(format!("an OpenXR face has {} channels, not {expressions}", OPENXR.len())));
    }
    let writes = CHANNELS
        .iter()
        .filter_map(|&(signal, channel, gain)| {
            let write = if setup.openxr_face {
                OPENXR.iter().position(|&name| name == channel).map(Write::Channel)
            } else {
                options.targets.iter().position(|t| t.name == channel).map(Write::Target)
            };
            write.map(|write| (signal, write, gain))
        })
        .collect();
    let fingers = names
        .iter()
        .enumerate()
        .filter(|(i, name)| is_finger(name) && !used.contains(&(i * 3)))
        .map(|(i, _)| i * 3)
        .collect();
    let voiced = options.speech.as_ref().map_or_else(Vec::new, |track| voicing(track, expressions));
    Ok(IdleRig {
        seed: setup.seed,
        writes,
        head: find("head"),
        neck: find("neck"),
        arms: [find("left_arm"), find("right_arm")],
        elbows: [find("left_elbow"), find("right_elbow")],
        hands: [find("left_hand"), find("right_hand")],
        fingers,
        voiced,
    })
}

/// An eye rotation within the gaze limits.
fn gaze(yaw: f32, pitch: f32) -> Quat {
    let yaw = yaw.clamp(-MAX_EYE_YAW, MAX_EYE_YAW);
    let pitch = pitch.clamp(-MAX_EYE_PITCH, MAX_EYE_PITCH);
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch)
}

/// Body v4 finger joints, such as `left_hand_index_2`.
fn is_finger(name: &str) -> bool {
    ["index", "middle", "ring", "pinky"].iter().any(|finger| {
        name.split_once("_hand_")
            .and_then(|(_, rest)| rest.strip_prefix(finger))
            .is_some_and(|rest| matches!(rest, "_1" | "_2" | "_3"))
    })
}

/// Whether each frame is voiced: its size is above 15% of the track's 95th percentile.
fn voicing(track: &SpeechTrack, expressions: usize) -> Vec<bool> {
    let energy: Vec<f32> = track
        .frames
        .chunks_exact(expressions)
        .map(|frame| frame.iter().map(|c| c * c).sum::<f32>().sqrt())
        .collect();
    let mut sorted = energy.clone();
    sorted.sort_by(f32::total_cmp);
    let p95 = sorted[((sorted.len() - 1) as f32 * 0.95) as usize];
    energy.iter().map(|&e| p95 > 0.0 && e > 0.15 * p95).collect()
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

    fn target(name: &str, delta: [f32; 4]) -> Target {
        Target { name: name.into(), delta: delta.to_vec() }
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
        assert!(close(&solver.solve(&input(0.05), None).expression, &[0.1, 0.2, 0.3, 0.4]));
        assert!(close(&solver.solve(&input(0.1), None).expression, &[0.5, 0.6, 0.7, 0.8]));
        assert!(close(&solver.solve(&input(0.2), None).expression, &[0.0; 4]), "after the track ends");

        let mut tracked = input(0.0);
        tracked.face =
            Some(Face { weights: vec![0.9, 0.0, 0.9, 0.9], tracked: Some(vec![true, true, false, false]) });
        assert!(
            close(&solver.solve(&tracked, None).expression, &[0.9, 0.0, 0.3, 0.4]),
            "a tracked zero wins"
        );
        tracked.face.as_mut().unwrap().tracked = None;
        assert!(close(&solver.solve(&tracked, None).expression, &[0.9, 0.0, 0.9, 0.9]));
    }

    #[test]
    fn expression_targets_add_below_tracking_and_speech() {
        let options = Options {
            targets: vec![target("a", [1.0, 0.0, 0.0, -1.0]), target("b", [0.0, 2.0, 0.0, 0.0])],
            ..Options::default()
        };
        let solver = Solver::new(&model(), options).unwrap();
        let mut frame = input(0.0);
        frame.pose = Some(Pose { weights: Some(vec![0.5, 0.25]), ..Pose::default() });
        assert!(close(&solver.solve(&frame, None).expression, &[0.5, 0.5, 0.0, -0.5]));
        frame.face = Some(Face { weights: vec![0.2; 4], tracked: None });
        assert!(close(&solver.solve(&frame, None).expression, &[0.7, 0.7, 0.2, -0.3]));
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
        let solved = solver.solve(&frame, None);
        assert!(close(&solved.rotations[6..9], &[0.0, 0.2, 0.0]), "{:?}", &solved.rotations[6..9]);
        assert!(close(&solved.rotations[9..12], &pose[9..12]), "an omitted eye keeps the pose");
        assert!(close(&solved.rotations[..6], &pose[..6]));
        assert_eq!(solved.translation, Vec3::X);

        frame.gaze[Side::Left as usize] = Some(Eye { yaw: 0.0, pitch: 1.0 });
        let solved = solver.solve(&frame, None);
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
        assert!(close(&solver.solve(&frame, None).rotations[12..15], &[0.5, 0.0, 0.0]));

        valid[6] = false;
        frame.pose = Some(Pose { rotations: Some(vec![0.25; 15]), ..Pose::default() });
        frame.hands[Side::Left as usize] = Some(Hand { orientations, valid });
        assert!(
            close(&solver.solve(&frame, None).rotations[12..15], &[0.25; 3]),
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
        assert!(
            bad(Options {
                targets: vec![Target { name: "a".into(), delta: vec![0.0; 3] }],
                ..Options::default()
            })
            .contains("expected 4")
        );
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
        rejects(input(1e300), "timeSeconds");
        rejects(input(MAX_TIME_SECONDS + 1.0), "timeSeconds");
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

    fn head_v4() -> GnmModel {
        GnmModel::from_pack(&named_rig_pack([0; 3], 68, &["neck", "head", "left_eye", "right_eye"])).unwrap()
    }

    fn idle_on(openxr_face: bool) -> IdleSetup {
        IdleSetup { seed: 4, openxr_face }
    }

    /// Solves `seconds` of input at 60 fps with idle motion.
    fn play(solver: &Solver, seconds: f64, input: impl Fn(f64) -> Input) -> Vec<Solved> {
        let mut idle = solver.idle().unwrap();
        (0..(seconds * 60.0) as usize)
            .map(|i| solver.solve(&input(i as f64 / 60.0), Some(&mut idle)))
            .collect()
    }

    #[test]
    fn idle_blinks_drive_head_v4_channels_unless_tracked() {
        let solver =
            Solver::new(&head_v4(), Options { idle: Some(idle_on(true)), ..Options::default() }).unwrap();
        let frames = play(&solver, 30.0, input);
        let closed = |f: &Solved| f.expression[12].min(f.expression[13]);
        assert!(frames.iter().any(|f| closed(f) > 0.99), "blinks close both eyes");
        assert!(frames.iter().all(|f| (0.05..0.5).contains(&f.expression[32])), "a resting smile");

        let mut tracked = vec![false; 68];
        tracked[12] = true;
        let frames = play(&solver, 30.0, |t| Input {
            face: Some(Face { weights: vec![0.3; 68], tracked: Some(tracked.clone()) }),
            ..input(t)
        });
        assert!(frames.iter().all(|f| (f.expression[12] - 0.3).abs() < 1e-6), "a tracked channel wins");
        assert!(frames.iter().any(|f| f.expression[13] > 0.99), "untracked channels still blink");
    }

    #[test]
    fn idle_eyes_yield_to_tracked_gaze_and_compose_onto_the_pose() {
        let solver =
            Solver::new(&head_v4(), Options { idle: Some(idle_on(true)), ..Options::default() }).unwrap();
        let mut pose = vec![0.0; 12];
        pose[3] = 0.5;
        let frames = play(&solver, 20.0, |t| Input {
            gaze: [Some(Eye { yaw: 0.1, pitch: 0.0 }), None],
            pose: Some(Pose { rotations: Some(pose.clone()), ..Pose::default() }),
            ..input(t)
        });
        assert!(frames.iter().all(|f| close(&f.rotations[6..9], &[0.0, 0.1, 0.0])), "tracked eye");
        assert!(frames.iter().any(|f| f.rotations[10].abs() > 0.03), "the untracked eye moves");
        assert!(frames.iter().all(|f| (f.rotations[3] - 0.5).abs() < 0.05), "the head keeps its pose");
        assert!(frames.iter().any(|f| f.rotations[4] != 0.0), "and moves around it");
        assert!(frames.iter().any(|f| f.translation.y > 0.001), "breathing");
    }

    #[test]
    fn idle_drives_body_targets_named_after_openxr_channels() {
        let options = Options {
            targets: vec![
                target("eyes_closed_l", [0.0, 0.0, 1.0, 0.0]),
                target("custom", [1.0, 0.0, 0.0, 0.0]),
            ],
            idle: Some(idle_on(false)),
            ..Options::default()
        };
        let solver = Solver::new(&model(), options).unwrap();
        let frames = play(&solver, 30.0, input);
        assert!(frames.iter().any(|f| f.expression[2] > 0.99), "the eyes_closed_l target blinks");
        assert!(frames.iter().all(|f| f.expression[0] == 0.0), "other targets stay at their weight");
        let mismatched = Options { idle: Some(idle_on(true)), ..Options::default() };
        assert!(
            matches!(Solver::new(&model(), mismatched), Err(DriverError::Invalid(m)) if m.contains("OpenXR face"))
        );
    }

    #[test]
    fn speech_sets_the_default_conversation_state() {
        let mut frames = vec![0.0; 68 * 30];
        for frame in 10..20 {
            frames[frame * 68 + 24] = 0.8;
        }
        let speech = SpeechTrack { frames, frames_per_second: 10.0 };
        let solver = Solver::new(
            &head_v4(),
            Options { speech: Some(speech), idle: Some(idle_on(true)), ..Options::default() },
        )
        .unwrap();
        let rig = solver.idle.as_ref().unwrap();
        let context = |time: f64| solver.context(rig, &input(time), Some((time * 10.0 + 1e-9) as usize));
        assert_eq!(context(0.2).conversation, Conversation::Listening);
        let before = context(0.7);
        assert_eq!(before.conversation, Conversation::Speaking);
        assert!(!before.voiced && before.onset_in.is_some_and(|onset| (onset - 0.3).abs() < 1e-6));
        assert!(context(1.5).voiced);
        let thinking = solver.context(
            rig,
            &Input { conversation: Some(Conversation::Thinking), ..input(1.5) },
            Some(15),
        );
        assert_eq!(thinking.conversation, Conversation::Thinking);
        assert!(matches!(
            solver.check(&Input { look: Some(Eye { yaw: f32::NAN, pitch: 0.0 }), ..input(0.0) }),
            Err(DriverError::Invalid(m)) if m.contains("lookDirection")
        ));
    }

    #[test]
    fn finger_names_are_body_v4_phalanges() {
        assert!(is_finger("left_hand_index_1") && is_finger("right_hand_pinky_3"));
        assert!(
            !is_finger("left_hand") && !is_finger("left_hand_thumb_1") && !is_finger("left_hand_index_4")
        );
    }

    #[test]
    fn the_latest_allowed_time_solves_promptly() {
        let solver =
            Solver::new(&head_v4(), Options { idle: Some(idle_on(true)), ..Options::default() }).unwrap();
        let late = input(MAX_TIME_SECONDS);
        solver.check(&late).unwrap();
        let mut idle = solver.idle().unwrap();
        let first = solver.solve(&input(0.0), Some(&mut idle));
        let last = solver.solve(&late, Some(&mut idle));
        assert!(first.expression.iter().chain(&last.expression).all(|v| v.is_finite()));
    }

    #[test]
    fn a_rig_without_expressions_rejects_speech() {
        let rig = GnmModel::from_pack(&named_rig_pack([0; 3], 0, &["root"])).unwrap();
        let speech = SpeechTrack { frames: vec![0.0; 4], frames_per_second: 30.0 };
        assert!(matches!(
            Solver::new(&rig, Options { speech: Some(speech), ..Options::default() }),
            Err(DriverError::Invalid(m)) if m.contains("no expression channels")
        ));
    }

    #[test]
    fn a_huge_speech_rate_saturates_the_frame_index() {
        let speech = SpeechTrack { frames: vec![0.5; 68], frames_per_second: 1e300 };
        let solver = Solver::new(
            &head_v4(),
            Options { speech: Some(speech), idle: Some(idle_on(true)), ..Options::default() },
        )
        .unwrap();
        let mut idle = solver.idle().unwrap();
        let solved = solver.solve(&input(MAX_TIME_SECONDS), Some(&mut idle));
        assert!(solved.expression.iter().all(|v| v.is_finite()));
    }
}

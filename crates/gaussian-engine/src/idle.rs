//! Motion the driver makes up for whatever nothing else drives: blinks, saccades, gaze breaks,
//! breathing, sway, head drift, resting smiles, lip parting, anticipation before speech and beat
//! gestures while speaking. Every value follows from the seed and the times it is sampled at.

use std::f32::consts::PI;

const DEGREE: f32 = PI / 180.0;

/// Expression signals the idle layer produces, each one weight from 0 to 1.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Signal {
    Blink = 0,
    Smile = 1,
    LipsPart = 2,
    BrowRaise = 3,
    EyesWide = 4,
}

pub(crate) const SIGNALS: usize = 5;

/// The `OpenXR` channels each signal drives, with their gains.
pub(crate) const CHANNELS: &[(Signal, &str, f32)] = &[
    (Signal::Blink, "eyes_closed_l", 1.0),
    (Signal::Blink, "eyes_closed_r", 1.0),
    (Signal::Smile, "lip_corner_puller_l", 1.0),
    (Signal::Smile, "lip_corner_puller_r", 1.0),
    (Signal::Smile, "cheek_raiser_l", 0.55),
    (Signal::Smile, "cheek_raiser_r", 0.55),
    (Signal::Smile, "lid_tightener_l", 0.42),
    (Signal::Smile, "lid_tightener_r", 0.42),
    (Signal::Smile, "dimpler_l", 0.35),
    (Signal::Smile, "dimpler_r", 0.35),
    (Signal::LipsPart, "jaw_drop", 1.0),
    (Signal::BrowRaise, "inner_brow_raiser_l", 1.0),
    (Signal::BrowRaise, "inner_brow_raiser_r", 1.0),
    (Signal::EyesWide, "upper_lid_raiser_l", 1.0),
    (Signal::EyesWide, "upper_lid_raiser_r", 1.0),
];

/// The 68 `XR_ANDROID_face_tracking` channels in order, which is also the `head-v4` rig order.
pub(crate) const OPENXR: [&str; 68] = [
    "brow_lowerer_l",
    "brow_lowerer_r",
    "cheek_puff_l",
    "cheek_puff_r",
    "cheek_raiser_l",
    "cheek_raiser_r",
    "cheek_suck_l",
    "cheek_suck_r",
    "chin_raiser_b",
    "chin_raiser_t",
    "dimpler_l",
    "dimpler_r",
    "eyes_closed_l",
    "eyes_closed_r",
    "eyes_look_down_l",
    "eyes_look_down_r",
    "eyes_look_left_l",
    "eyes_look_left_r",
    "eyes_look_right_l",
    "eyes_look_right_r",
    "eyes_look_up_l",
    "eyes_look_up_r",
    "inner_brow_raiser_l",
    "inner_brow_raiser_r",
    "jaw_drop",
    "jaw_sideways_left",
    "jaw_sideways_right",
    "jaw_thrust",
    "lid_tightener_l",
    "lid_tightener_r",
    "lip_corner_depressor_l",
    "lip_corner_depressor_r",
    "lip_corner_puller_l",
    "lip_corner_puller_r",
    "lip_funneler_lb",
    "lip_funneler_lt",
    "lip_funneler_rb",
    "lip_funneler_rt",
    "lip_pressor_l",
    "lip_pressor_r",
    "lip_pucker_l",
    "lip_pucker_r",
    "lip_stretcher_l",
    "lip_stretcher_r",
    "lip_suck_lb",
    "lip_suck_lt",
    "lip_suck_rb",
    "lip_suck_rt",
    "lip_tightener_l",
    "lip_tightener_r",
    "lips_toward",
    "lower_lip_depressor_l",
    "lower_lip_depressor_r",
    "mouth_left",
    "mouth_right",
    "nose_wrinkler_l",
    "nose_wrinkler_r",
    "outer_brow_raiser_l",
    "outer_brow_raiser_r",
    "upper_lid_raiser_l",
    "upper_lid_raiser_r",
    "upper_lip_raiser_l",
    "upper_lip_raiser_r",
    "tongue_out",
    "tongue_left",
    "tongue_right",
    "tongue_up",
    "tongue_down",
];

/// What the conversation is doing at one sample.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Conversation {
    /// Resting gaze breaks and blinks.
    Listening,
    /// Narrower saccades, calmer drift, beat gestures.
    Speaking,
    /// Gaze turned slightly away.
    Thinking,
}

/// The surroundings of one sample.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Context {
    pub conversation: Conversation,
    /// Whether the speech track is voiced now.
    pub voiced: bool,
    /// Seconds until the speech track next becomes voiced, if that is soon.
    pub onset_in: Option<f64>,
    /// Resting gaze yaw and pitch, in radians.
    pub look: [f32; 2],
}

/// One sample of idle motion. Rotations are bone-local axis-angle radians.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Frame {
    pub signals: [f32; SIGNALS],
    /// Eye yaw and pitch, in radians, before the driver's gaze limits.
    pub eyes: [f32; 2],
    pub head: [f32; 3],
    pub neck: [f32; 3],
    /// Root offset in metres.
    pub translation: [f32; 3],
    pub arms: [[f32; 3]; 2],
    pub elbows: [[f32; 3]; 2],
    pub hands: [[f32; 3]; 2],
    pub fingers: [f32; 3],
}

/// `SplitMix64`.
#[derive(Clone, Debug)]
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`.
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn range(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    fn chance(&mut self, probability: f64) -> bool {
        self.unit() < probability
    }
}

fn smoothstep(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Smoothed value noise in `[-1, 1]`: random values a segment apart, eased between.
#[derive(Clone, Debug)]
struct Noise {
    rng: Rng,
    hz: f64,
    start: f64,
    length: f64,
    from: f64,
    to: f64,
}

impl Noise {
    fn new(rng: &mut Rng, hz: f64) -> Self {
        let mut own = Rng(rng.next());
        let from = own.range(-1.0, 1.0);
        let to = own.range(-1.0, 1.0);
        let length = own.range(0.75, 1.25) / hz;
        Self { rng: own, hz, start: f64::NAN, length, from, to }
    }

    fn value(&mut self, t: f64) -> f64 {
        if self.start.is_nan() || t - self.start > 8.0 * self.length {
            self.start = t;
        }
        while t >= self.start + self.length {
            self.start += self.length;
            self.from = self.to;
            self.to = self.rng.range(-1.0, 1.0);
            self.length = self.rng.range(0.75, 1.25) / self.hz;
        }
        self.from + (self.to - self.from) * smoothstep((t - self.start) / self.length)
    }
}

/// A rise-then-fall event.
#[derive(Clone, Copy, Debug)]
struct Pulse {
    start: f64,
    rise: f64,
    fall: f64,
    peak: f64,
}

impl Pulse {
    fn value(&self, t: f64) -> f64 {
        let x = t - self.start;
        if x < 0.0 || x > self.rise + self.fall {
            0.0
        } else if x < self.rise {
            self.peak * smoothstep(x / self.rise)
        } else {
            self.peak * (1.0 - smoothstep((x - self.rise) / self.fall))
        }
    }

    fn end(&self) -> f64 {
        self.start + self.rise + self.fall
    }
}

#[derive(Clone, Copy, Debug)]
struct Glance {
    start: f64,
    hold: f64,
    yaw: f64,
    pitch: f64,
}

impl Glance {
    const EASE: f64 = 0.15;

    fn amount(&self, t: f64) -> f64 {
        let x = t - self.start;
        let total = self.hold + 2.0 * Self::EASE;
        if x < 0.0 || x > total {
            0.0
        } else {
            smoothstep(x / Self::EASE).min(smoothstep((total - x) / Self::EASE))
        }
    }

    fn end(&self) -> f64 {
        self.start + self.hold + 2.0 * Self::EASE
    }
}

#[derive(Clone, Copy, Debug)]
struct Beat {
    start: f64,
    duration: f64,
    amplitude: f64,
    side: usize,
}

impl Beat {
    fn envelope(&self, t: f64) -> f64 {
        let x = (t - self.start) / self.duration;
        if !(0.0..=1.0).contains(&x) {
            0.0
        } else if x < 0.35 {
            smoothstep(x / 0.35)
        } else {
            1.0 - smoothstep((x - 0.35) / 0.65)
        }
    }
}

/// The idle generator for one driver. Sample it with non-decreasing times.
#[derive(Clone, Debug)]
pub(crate) struct Idle {
    seed: u64,
    rng: Rng,
    last: Option<f64>,
    blink: Option<Pulse>,
    double_blink_at: Option<f64>,
    saccade: ([f64; 2], [f64; 2], f64),
    next_saccade: f64,
    glance: Option<Glance>,
    next_glance: f64,
    aversion: f64,
    head: [f64; 2],
    breath_hz: f64,
    breath: (f64, f64),
    sway: [Noise; 2],
    drift: [Noise; 2],
    resting_smile: Noise,
    smile: Option<Pulse>,
    next_smile: f64,
    lips: Option<Pulse>,
    next_lips: f64,
    anticipation: Option<f64>,
    quiet_since: Option<f64>,
    voiced_since: Option<f64>,
    /// Set when voicing starts after enough quiet, until a beat fires.
    armed: bool,
    beat: Option<Beat>,
    next_beat: f64,
    wrist: [Noise; 2],
    arm: [Noise; 2],
    finger_hz: f64,
}

impl Idle {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng(seed);
        let sway = [Noise::new(&mut rng, 0.15), Noise::new(&mut rng, 0.15 * std::f64::consts::E)];
        let drift = [Noise::new(&mut rng, 0.2), Noise::new(&mut rng, 0.2)];
        let resting_smile = Noise::new(&mut rng, 0.05);
        let wrist = [Noise::new(&mut rng, 0.18), Noise::new(&mut rng, 0.18)];
        let arm = [Noise::new(&mut rng, 0.12), Noise::new(&mut rng, 0.12)];
        let breath_hz = rng.range(0.2, 0.27);
        let finger_hz = rng.range(0.3, 0.75);
        Self {
            seed,
            rng,
            last: None,
            blink: None,
            double_blink_at: None,
            saccade: ([0.0; 2], [0.0; 2], f64::NEG_INFINITY),
            next_saccade: 0.0,
            glance: None,
            next_glance: 0.0,
            aversion: 0.0,
            head: [0.0; 2],
            breath_hz,
            breath: (f64::NAN, 1.0),
            sway,
            drift,
            resting_smile,
            smile: None,
            next_smile: 0.0,
            lips: None,
            next_lips: 0.0,
            anticipation: None,
            quiet_since: None,
            voiced_since: None,
            armed: false,
            beat: None,
            next_beat: 0.0,
            wrist,
            arm,
            finger_hz,
        }
    }

    /// Starts again from the seed, for example after a seek.
    pub fn reset(&mut self) {
        *self = Self::new(self.seed);
    }

    fn schedule(&mut self, t: f64) {
        self.next_saccade = t + self.rng.range(0.3, 2.0);
        self.next_glance = t + self.rng.range(1.5, 3.0);
        self.next_smile = t + self.rng.range(8.0, 24.0);
        self.next_lips = t + self.rng.range(6.0, 19.0);
        self.breath = (t, self.breath_period());
    }

    fn breath_period(&mut self) -> f64 {
        self.rng.range(0.74, 1.26) / self.breath_hz
    }

    /// The motion at `t`, which must not be lower than the previous call's.
    pub fn sample(&mut self, t: f64, context: Context) -> Frame {
        let dt = match self.last {
            None => {
                self.schedule(t);
                0.0
            }
            Some(last) => (t - last).clamp(0.0, 0.25),
        };
        self.last = Some(t);
        let speaking = context.conversation == Conversation::Speaking;
        let mut frame = Frame::default();

        frame.signals[Signal::Blink as usize] = self.blinks(t, dt, speaking && !context.voiced) as f32;
        let eyes = self.gaze(t, dt, speaking, context);
        frame.eyes = [eyes[0] as f32, eyes[1] as f32];

        let follow = 1.0 - (-dt / 0.35).exp();
        for axis in 0..2 {
            self.head[axis] += (0.35 * eyes[axis] - self.head[axis]) * follow;
        }
        let calm = if speaking { 0.7 } else { 1.0 };
        let drift = 0.3 * f64::from(DEGREE) * calm;
        let head_yaw = self.head[0] + drift * self.drift[0].value(t);
        let head_pitch = self.head[1] + drift * self.drift[1].value(t);
        frame.head = [-head_pitch as f32, head_yaw as f32, 0.0];

        let anticipating = self.anticipate(t, context.onset_in);
        let breath = self.breathe(t) * if anticipating > 0.0 { 1.4 } else { 1.0 };
        frame.neck = [-(0.3 * f64::from(DEGREE) * breath) as f32, 0.0, 0.0];
        let sway = 0.0153 * (0.65 * self.sway[0].value(t) + 0.35 * self.sway[1].value(t));
        frame.translation = [sway as f32, (0.0018 * breath) as f32, 0.0];
        frame.signals[Signal::EyesWide as usize] = (0.15 * anticipating) as f32;

        let (smile, lips) = self.face(t);
        frame.signals[Signal::Smile as usize] = smile as f32;
        frame.signals[Signal::LipsPart as usize] = lips as f32;

        let beat = self.beats(t, speaking && context.voiced);
        frame.signals[Signal::BrowRaise as usize] = (0.2 * beat.map_or(0.0, |(_, value)| value)) as f32;
        for side in 0..2 {
            let swing = beat.filter(|&(beat_side, _)| beat_side == side).map_or(0.0, |(_, value)| value);
            frame.elbows[side] = [0.0, swing as f32, 0.0];
            let wrist = 7.0 * f64::from(DEGREE) * self.wrist[side].value(t) + 0.5 * swing;
            frame.hands[side] = [wrist as f32, 0.0, 0.0];
            frame.arms[side] = [(1.5 * f64::from(DEGREE) * self.arm[side].value(t)) as f32, 0.0, 0.0];
        }
        let wiggle = 5.0 * f64::from(DEGREE) * (2.0 * std::f64::consts::PI * self.finger_hz * t).sin();
        frame.fingers = [wiggle as f32, 0.0, 0.0];
        frame
    }

    fn blinks(&mut self, t: f64, dt: f64, speech_gap: bool) -> f64 {
        if let Some(at) = self.double_blink_at.filter(|&at| t >= at) {
            self.double_blink_at = None;
            self.blink = Some(Pulse { start: at, rise: 0.12, fall: 0.18, peak: 1.0 });
        }
        let ready = self.blink.is_none_or(|blink| t >= blink.end() + 0.35);
        if ready && self.double_blink_at.is_none() {
            let after_saccade = t - self.saccade.2 < 0.3;
            let rate = 0.2 * if speech_gap { 4.0 } else { 1.0 } * if after_saccade { 3.0 } else { 1.0 };
            if self.rng.chance(1.0 - (-rate * dt).exp()) {
                self.blink = Some(Pulse { start: t, rise: 0.12, fall: 0.18, peak: 1.0 });
                if self.rng.chance(0.2) {
                    self.double_blink_at = Some(t + 0.25 + 0.3);
                }
            }
        }
        self.blink.map_or(0.0, |blink| blink.value(t))
    }

    fn gaze(&mut self, t: f64, dt: f64, speaking: bool, context: Context) -> [f64; 2] {
        if t >= self.next_saccade {
            let reach = f64::from(if speaking { 0.8 } else { 2.0 } * DEGREE);
            let target = [self.rng.range(-reach, reach), self.rng.range(-reach, reach)];
            self.saccade = (self.saccade_now(t), target, t);
            self.next_saccade = t + self.rng.range(0.3, 2.0);
        }
        if t >= self.next_glance && self.glance.is_none_or(|glance| t >= glance.end()) {
            let side = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
            self.glance = Some(Glance {
                start: t,
                hold: self.rng.range(0.5, 1.6),
                yaw: side * self.rng.range(4.0, 8.0) * f64::from(DEGREE),
                pitch: self.rng.range(-3.0, 1.0) * f64::from(DEGREE),
            });
            self.next_glance = t + self.rng.range(3.0, 4.0);
        }
        let thinking = if context.conversation == Conversation::Thinking { 1.0 } else { 0.0 };
        self.aversion += (thinking - self.aversion) * (1.0 - (-dt / 0.25).exp());
        let saccade = self.saccade_now(t);
        let limit = f64::from(5.0 * DEGREE);
        let glance = self.glance.map_or([0.0; 2], |g| [g.yaw * g.amount(t), g.pitch * g.amount(t)]);
        let aversion = [2.5 * f64::from(DEGREE) * self.aversion, -1.2 * f64::from(DEGREE) * self.aversion];
        std::array::from_fn(|axis| {
            f64::from(context.look[axis]) + saccade[axis].clamp(-limit, limit) + glance[axis] + aversion[axis]
        })
    }

    fn saccade_now(&self, t: f64) -> [f64; 2] {
        let (from, to, start) = self.saccade;
        let x = ((t - start) / 0.04).clamp(0.0, 1.0);
        [from[0] + (to[0] - from[0]) * x, from[1] + (to[1] - from[1]) * x]
    }

    /// From 0 at rest to 1 at the top of an inhale.
    fn breathe(&mut self, t: f64) -> f64 {
        while t >= self.breath.0 + self.breath.1 {
            self.breath.0 += self.breath.1;
            self.breath.1 = self.breath_period();
            if t - self.breath.0 > 8.0 * self.breath.1 {
                self.breath.0 = t;
            }
        }
        let phase = (t - self.breath.0) / self.breath.1;
        if phase < 0.4 { smoothstep(phase / 0.4) } else { 1.0 - smoothstep((phase - 0.4) / 0.6) }
    }

    fn anticipate(&mut self, t: f64, onset_in: Option<f64>) -> f64 {
        if self.anticipation.is_none_or(|start| t > start + 0.7)
            && let Some(onset) = onset_in.filter(|onset| (0.25..=0.4).contains(onset))
        {
            self.anticipation = Some(t + onset - 0.4);
        }
        self.anticipation.map_or(0.0, |start| Pulse { start, rise: 0.1, fall: 0.6, peak: 1.0 }.value(t))
    }

    fn face(&mut self, t: f64) -> (f64, f64) {
        if t >= self.next_smile {
            self.smile = Some(Pulse { start: t, rise: 0.42, fall: 1.1, peak: self.rng.range(0.24, 0.46) });
            self.next_smile = t + self.rng.range(8.0, 24.0);
        }
        if t >= self.next_lips {
            self.lips = Some(Pulse { start: t, rise: 0.4, fall: 0.8, peak: self.rng.range(0.05, 0.13) });
            self.next_lips = t + self.rng.range(6.0, 19.0);
        }
        let resting = 0.08 + 0.03 * self.resting_smile.value(t);
        let smile = resting.max(self.smile.map_or(0.0, |pulse| pulse.value(t)));
        (smile, self.lips.map_or(0.0, |pulse| pulse.value(t)))
    }

    /// The side and swing of the current beat, in radians.
    fn beats(&mut self, t: f64, voiced: bool) -> Option<(usize, f64)> {
        if voiced {
            if let Some(quiet) = self.quiet_since.take() {
                self.armed = t - quiet >= 0.28;
                self.voiced_since = Some(t);
            }
        } else {
            self.voiced_since = None;
            self.quiet_since.get_or_insert(t);
        }
        let onset = self.voiced_since.map(|since| t - since);
        if self.armed && onset.is_some_and(|onset| onset > 0.5) {
            self.armed = false;
        }
        if self.armed && onset.is_some_and(|onset| onset >= 0.08) && t >= self.next_beat {
            let duration = self.rng.range(0.8, 1.2);
            self.beat = Some(Beat {
                start: t,
                duration,
                amplitude: self.rng.range(0.22, 0.4),
                side: usize::from(self.rng.chance(0.5)),
            });
            self.next_beat = t + duration + self.rng.range(2.0, 4.0);
            self.armed = false;
        }
        self.beat.map(|beat| (beat.side, beat.amplitude * beat.envelope(t))).filter(|&(_, swing)| swing > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listening() -> Context {
        Context { conversation: Conversation::Listening, voiced: false, onset_in: None, look: [0.0; 2] }
    }

    fn run(seed: u64, seconds: f64, fps: f64, context: impl Fn(f64) -> Context) -> Vec<(f64, Frame)> {
        let mut idle = Idle::new(seed);
        let frames = (seconds * fps) as usize;
        (0..frames)
            .map(|i| {
                let t = i as f64 / fps;
                (t, idle.sample(t, context(t)))
            })
            .collect()
    }

    fn blinks(frames: &[(f64, Frame)]) -> usize {
        let closed: Vec<bool> = frames.iter().map(|(_, f)| f.signals[Signal::Blink as usize] > 0.5).collect();
        closed.windows(2).filter(|w| !w[0] && w[1]).count()
    }

    #[test]
    fn the_seed_decides_every_frame() {
        let a = run(7, 20.0, 60.0, |_| listening());
        assert_eq!(a, run(7, 20.0, 60.0, |_| listening()));
        assert_ne!(a, run(8, 20.0, 60.0, |_| listening()));
    }

    #[test]
    fn blinks_come_about_every_four_seconds_at_any_frame_rate() {
        for fps in [30.0, 60.0, 120.0] {
            let frames = run(3, 600.0, fps, |_| listening());
            let per_minute = blinks(&frames) as f64 / 10.0;
            assert!((10.0..=26.0).contains(&per_minute), "{per_minute} blinks a minute at {fps} fps");
            let peak = frames.iter().map(|(_, f)| f.signals[Signal::Blink as usize]).fold(0.0, f32::max);
            assert!(peak > 0.99, "a blink closes the eyes");
        }
    }

    #[test]
    fn eye_contact_breaks_within_three_and_a_half_seconds() {
        let mut idle = Idle::new(5);
        let mut contact_since = 0.0;
        let mut breaks = 0;
        for i in 0..120 * 60 {
            let t = f64::from(i) / 60.0;
            let frame = idle.sample(t, listening());
            let glance = idle.glance.filter(|glance| glance.amount(t) > 0.0);
            match glance {
                Some(glance) => {
                    if contact_since < glance.start {
                        breaks += 1;
                    }
                    contact_since = glance.end();
                    if glance.amount(t) > 1.0 - 1e-9 {
                        assert!(frame.eyes[0].abs() >= 2.0 * DEGREE, "a full break shows past any saccade");
                    }
                }
                None => assert!(t - contact_since < 3.5, "eye contact held from {contact_since} s to {t} s"),
            }
        }
        assert!(breaks >= 30, "{breaks} gaze breaks in two minutes");
    }

    #[test]
    fn gaze_rests_on_the_look_direction_and_thinking_turns_it_away() {
        let mean_yaw = |frames: &[(f64, Frame)]| {
            frames.iter().skip(60).map(|(_, f)| f64::from(f.eyes[0])).sum::<f64>()
                / (frames.len() - 60) as f64
        };
        let look = Context { look: [0.3, 0.0], ..listening() };
        let resting = mean_yaw(&run(9, 60.0, 60.0, |_| look));
        assert!((resting - 0.3).abs() < 0.035, "{resting}");
        let thinking =
            mean_yaw(&run(9, 60.0, 60.0, |_| Context { conversation: Conversation::Thinking, ..look }));
        let shift = (thinking - resting) / f64::from(DEGREE);
        assert!((1.8..=3.2).contains(&shift), "thinking shifts gaze by {shift} degrees");
    }

    #[test]
    fn beats_follow_speech_onsets_only_while_speaking() {
        // Voiced for 2 s, quiet for 1 s, repeating.
        let talk =
            |conversation| move |t: f64| Context { conversation, voiced: t % 3.0 < 2.0, ..listening() };
        let swings = |frames: &[(f64, Frame)]| {
            frames
                .iter()
                .filter(|(_, f)| f.elbows.iter().any(|e| e[1] > 0.05))
                .map(|(t, _)| *t)
                .collect::<Vec<_>>()
        };
        let speaking = swings(&run(11, 60.0, 60.0, talk(Conversation::Speaking)));
        assert!(!speaking.is_empty(), "speaking gestures");
        assert!(speaking.iter().all(|t| t % 3.0 >= 0.08), "a beat starts after voicing has lasted 80 ms");
        assert!(swings(&run(11, 60.0, 60.0, talk(Conversation::Listening))).is_empty(), "listening is still");
        let starts: Vec<f64> = speaking.windows(2).filter(|w| w[1] - w[0] > 0.1).map(|w| w[1]).collect();
        assert!(starts.windows(2).all(|w| w[1] - w[0] >= 2.8), "beats rest at least two seconds: {starts:?}");
    }

    #[test]
    fn the_eyes_widen_just_before_speech() {
        let onset = 10.0;
        let frames = run(13, 12.0, 60.0, |t| Context {
            onset_in: (t < onset && onset - t <= 0.5).then_some(onset - t),
            voiced: t >= onset,
            ..listening()
        });
        let wide = |range: std::ops::Range<f64>| {
            frames
                .iter()
                .filter(|(t, _)| range.contains(t))
                .map(|(_, f)| f.signals[Signal::EyesWide as usize])
                .fold(0.0, f32::max)
        };
        assert!(wide(9.5..10.3) > 0.12, "widens before the onset");
        assert_eq!(wide(0.0..9.0), 0.0);
    }

    #[test]
    fn reset_starts_again_from_the_seed() {
        let mut idle = Idle::new(21);
        let first: Vec<Frame> = (0..300).map(|i| idle.sample(f64::from(i) / 60.0, listening())).collect();
        idle.reset();
        let again: Vec<Frame> = (0..300).map(|i| idle.sample(f64::from(i) / 60.0, listening())).collect();
        assert_eq!(first, again);
    }

    #[test]
    fn the_openxr_order_matches_the_studio_exporter() {
        let studio = include_str!("../../../sidecar/studio.py");
        let start = studio.find("OPENXR = \"\"\"").unwrap() + 12;
        let end = start + studio[start..].find("\"\"\"").unwrap();
        let names: Vec<&str> = studio[start..end].split_whitespace().collect();
        assert_eq!(names, OPENXR);
        assert!(CHANNELS.iter().all(|(_, name, _)| OPENXR.contains(name)));
    }
}

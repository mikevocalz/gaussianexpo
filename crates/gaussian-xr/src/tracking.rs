use crate::CanonicalFaceFrame;

/// Public `OpenXR` face-tracking state reduced to the states the backend uses.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrackingState {
    /// Tracking is paused but may resume.
    Paused,
    /// Tracking stopped while the tracker still exists.
    Stopped,
    /// The face is currently tracked.
    Tracking,
}

/// One face sample after platform adaptation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceSample {
    /// Canonical values supplied by the platform.
    pub frame: CanonicalFaceFrame,
    /// Platform tracking state for this sample.
    pub tracking_state: TrackingState,
    /// Whether the platform says the sample values are valid.
    pub is_valid: bool,
    /// Platform sample time in nanoseconds when the runtime provides one.
    pub sample_time: Option<i64>,
}

/// Where a drive output came from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DriveSource {
    /// A valid live tracking sample.
    Live,
    /// The last valid sample is being held; `frames` is the count of invalid frames.
    Held {
        /// Number of consecutive invalid frames, starting at one.
        frames: u16,
    },
    /// The held pose is fading to neutral. Progress is integer percent for testable output.
    FadeToNeutral {
        /// Fade progress times 100.
        progress_times_100: u8,
    },
    /// Neutral is being driven because no valid pose is available or the fade completed.
    Neutral,
}

/// Output of the invalid-frame policy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriveOutput {
    /// Canonical frame to convert into rig expression residuals.
    pub frame: CanonicalFaceFrame,
    /// How `frame` was selected.
    pub source: DriveSource,
}

/// Holds the last valid pose briefly, then fades to neutral.
///
/// The frame counts are `GaussianExpo` policy, not a claim about Doppel or Android platform internals.
#[derive(Clone, Debug)]
pub struct InvalidFramePolicy {
    hold_frames: u16,
    fade_frames: u16,
    invalid_frames: u16,
    last_valid: Option<CanonicalFaceFrame>,
}

impl Default for InvalidFramePolicy {
    fn default() -> Self {
        Self::with_frames(6, 12)
    }
}

impl InvalidFramePolicy {
    /// Creates a policy that holds `hold_frames` invalid frames and then fades over `fade_frames`.
    #[must_use]
    pub const fn with_frames(hold_frames: u16, fade_frames: u16) -> Self {
        Self { hold_frames, fade_frames, invalid_frames: 0, last_valid: None }
    }

    /// Ingests one platform sample and returns the frame that may drive the rig.
    pub fn ingest(&mut self, sample: FaceSample) -> DriveOutput {
        if sample.tracking_state == TrackingState::Tracking && sample.is_valid {
            self.invalid_frames = 0;
            self.last_valid = Some(sample.frame);
            return DriveOutput { frame: sample.frame, source: DriveSource::Live };
        }

        self.invalid_frames = self.invalid_frames.saturating_add(1);
        let Some(last_valid) = self.last_valid else {
            return DriveOutput { frame: CanonicalFaceFrame::neutral(), source: DriveSource::Neutral };
        };
        if self.invalid_frames <= self.hold_frames {
            return DriveOutput {
                frame: last_valid,
                source: DriveSource::Held { frames: self.invalid_frames },
            };
        }

        let fade_index = self.invalid_frames - self.hold_frames;
        if self.fade_frames == 0 || fade_index >= self.fade_frames {
            return DriveOutput { frame: CanonicalFaceFrame::neutral(), source: DriveSource::Neutral };
        }
        let progress = f32::from(fade_index) / f32::from(self.fade_frames);
        DriveOutput {
            frame: last_valid.lerp(CanonicalFaceFrame::neutral(), progress),
            source: DriveSource::FadeToNeutral { progress_times_100: (progress * 100.0).round() as u8 },
        }
    }
}

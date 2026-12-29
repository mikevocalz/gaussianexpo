//! FaceTester-compatible CI scenarios that need no headset.

use gaussian_xr::{
    CanonicalBlendshape, CanonicalFaceFrame, DriveSource, FaceSample, FaceTesterSimulator,
    InvalidFramePolicy, TrackingState,
};

fn live_frame(jaw_drop: f32) -> CanonicalFaceFrame {
    let mut frame = CanonicalFaceFrame::neutral();
    frame.blendshapes[CanonicalBlendshape::JawDrop as usize] = jaw_drop;
    frame
}

#[test]
fn axr_f_001_facetester_invalid_input_is_paused_and_does_not_drive_the_rig() {
    let mut tester = FaceTesterSimulator::default();
    tester.set_blend_shape_values(&live_frame(1.0).blendshapes).unwrap();
    tester.is_valid = false;

    let mut policy = InvalidFramePolicy::default();
    let output = policy.ingest(tester.sample());
    assert_eq!(output.source, DriveSource::Neutral);
    assert_eq!(output.frame.blendshapes[CanonicalBlendshape::JawDrop as usize], 0.0);
}

#[test]
fn axr_f_002_invalid_frames_hold_last_pose_then_fade_to_neutral() {
    let mut policy = InvalidFramePolicy::with_frames(2, 2);
    let live = FaceSample {
        frame: live_frame(0.8),
        tracking_state: TrackingState::Tracking,
        is_valid: true,
        sample_time: Some(100),
    };
    let output = policy.ingest(live);
    assert_eq!(output.source, DriveSource::Live);

    let invalid = FaceSample {
        frame: live_frame(0.0),
        tracking_state: TrackingState::Paused,
        is_valid: false,
        sample_time: Some(200),
    };
    assert_eq!(policy.ingest(invalid).source, DriveSource::Held { frames: 1 });
    assert_eq!(policy.ingest(invalid).source, DriveSource::Held { frames: 2 });

    let first_fade = policy.ingest(invalid);
    assert_eq!(first_fade.source, DriveSource::FadeToNeutral { progress_times_100: 50 });
    assert!((first_fade.frame.blendshapes[CanonicalBlendshape::JawDrop as usize] - 0.4).abs() < 1e-6);

    let neutral = policy.ingest(invalid);
    assert_eq!(neutral.source, DriveSource::Neutral);
    assert_eq!(neutral.frame.blendshapes[CanonicalBlendshape::JawDrop as usize], 0.0);
}

#[test]
fn axr_f_003_valid_tracking_resumes_live_after_a_pause() {
    let mut tester = FaceTesterSimulator::default();
    tester.set_blend_shape_values(&live_frame(0.6).blendshapes).unwrap();
    tester.is_valid = true;

    let mut policy = InvalidFramePolicy::default();
    assert_eq!(policy.ingest(tester.sample()).source, DriveSource::Live);

    tester.is_valid = false;
    let held = policy.ingest(tester.sample());
    assert!(matches!(held.source, DriveSource::Held { .. }));

    tester.is_valid = true;
    tester.set_blend_shape_values(&live_frame(0.2).blendshapes).unwrap();
    let resumed = policy.ingest(tester.sample());
    assert_eq!(resumed.source, DriveSource::Live);
    assert_eq!(resumed.frame.blendshapes[CanonicalBlendshape::JawDrop as usize], 0.2);
}

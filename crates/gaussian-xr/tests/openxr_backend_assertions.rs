//! Assertions for Android XR backend startup and adapter ordering.

use gaussian_xr::{
    ANDROID_XR_BLENDSHAPE_COUNT, BackendSelection, BootstrapStep, CanonicalBlendshape, CapabilityReport,
    CapabilityState, FaceConfidenceRegion, JETPACK_XR_FACE_BOOTSTRAP_ORDER, OPENXR_BOOTSTRAP_ORDER,
    PermissionState, adapt_android_xr, select_backend,
};

#[test]
fn axr_o_001_extension_support_permission_mode_tracker_calibration_order_is_fixed() {
    assert_eq!(
        OPENXR_BOOTSTRAP_ORDER,
        [
            BootstrapStep::EnableAndroidFaceTrackingExtension,
            BootstrapStep::QuerySystemFaceTrackingSupport,
            BootstrapStep::EnsureFaceTrackingPermission,
            BootstrapStep::CreateXrSession,
            BootstrapStep::CreateFaceTracker,
            BootstrapStep::QueryCalibrationState,
            BootstrapStep::PollFaceState,
        ]
    );
}

#[test]
fn axr_o_002_unsupported_system_selects_mediapipe_fallback() {
    let report = CapabilityReport {
        extension_available: CapabilityState::Supported,
        supports_face_tracking: CapabilityState::Unsupported,
        face_tracking_permission: PermissionState::Granted,
        blend_shapes_configuration: CapabilityState::Supported,
    };
    assert_eq!(select_backend(&report), BackendSelection::MediaPipeFallback);
}

#[test]
fn axr_o_003_missing_permission_is_a_runtime_permission_step_not_a_fallback() {
    let report = CapabilityReport {
        extension_available: CapabilityState::Supported,
        supports_face_tracking: CapabilityState::Supported,
        face_tracking_permission: PermissionState::Missing,
        blend_shapes_configuration: CapabilityState::Supported,
    };
    assert_eq!(select_backend(&report), BackendSelection::RequestFaceTrackingPermission);
}

#[test]
fn axr_a_001_android_xr_adapter_preserves_the_68_openxr_channel_order() {
    assert_eq!(CanonicalBlendshape::ALL.len(), ANDROID_XR_BLENDSHAPE_COUNT);
    assert_eq!(CanonicalBlendshape::ALL[0], CanonicalBlendshape::BrowLowererL);
    assert_eq!(CanonicalBlendshape::ALL[24], CanonicalBlendshape::JawDrop);
    assert_eq!(CanonicalBlendshape::ALL[50], CanonicalBlendshape::LipsToward);
    assert_eq!(CanonicalBlendshape::ALL[67], CanonicalBlendshape::TongueDown);

    let mut input = [0.0; ANDROID_XR_BLENDSHAPE_COUNT];
    input[24] = 0.75;
    input[50] = 0.25;
    let frame = adapt_android_xr(&input, &[0.1, 0.2, 0.3]).unwrap();
    assert_eq!(frame.blendshapes[CanonicalBlendshape::JawDrop as usize], 0.75);
    assert_eq!(frame.blendshapes[CanonicalBlendshape::LipsToward as usize], 0.25);
    assert_eq!(frame.region_confidence, [0.1, 0.2, 0.3]);
    assert_eq!(frame.confidence(FaceConfidenceRegion::Lower), 0.1);
    assert_eq!(frame.confidence(FaceConfidenceRegion::LeftUpper), 0.2);
    assert_eq!(frame.confidence(FaceConfidenceRegion::RightUpper), 0.3);
}

#[test]
fn axr_a_002_adapter_rejects_wrong_length_non_finite_and_out_of_range_values() {
    assert!(adapt_android_xr(&[0.0; 67], &[0.0; 3]).is_err());
    assert!(adapt_android_xr(&[0.0; 68], &[0.0; 2]).is_err());

    let mut non_finite = [0.0; 68];
    non_finite[12] = f32::NAN;
    assert!(adapt_android_xr(&non_finite, &[0.0; 3]).is_err());

    let mut out_of_range = [0.0; 68];
    out_of_range[12] = 1.01;
    assert!(adapt_android_xr(&out_of_range, &[0.0; 3]).is_err());
}

#[test]
fn axr_o_004_jetpack_blendshape_mode_is_configured_before_getting_the_user_face() {
    assert_eq!(
        JETPACK_XR_FACE_BOOTSTRAP_ORDER,
        [
            BootstrapStep::EnsureFaceTrackingPermission,
            BootstrapStep::CreateXrSession,
            BootstrapStep::ConfigureBlendShapeMode,
            BootstrapStep::GetUserFace,
            BootstrapStep::CollectFaceState,
        ]
    );
}

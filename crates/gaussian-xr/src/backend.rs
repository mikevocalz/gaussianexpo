/// Ordered backend startup step.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BootstrapStep {
    /// Put `XR_ANDROID_face_tracking` in the instance extension list.
    EnableAndroidFaceTrackingExtension,
    /// Extend system properties with `XrSystemFaceTrackingPropertiesANDROID` and read support.
    QuerySystemFaceTrackingSupport,
    /// Ensure the dangerous Android permission is declared and granted at runtime.
    EnsureFaceTrackingPermission,
    /// Create the `OpenXR` session in which a native tracker will be active.
    CreateXrSession,
    /// Configure `FaceTrackingMode.BLEND_SHAPES` in the Jetpack XR path.
    ConfigureBlendShapeMode,
    /// Create the native face tracker only after support, permission and session are known.
    CreateFaceTracker,
    /// Query calibration after the tracker exists; service-not-ready is retryable.
    QueryCalibrationState,
    /// Poll native face state for each rendered frame using the frame time.
    PollFaceState,
    /// Get the user face object in the Jetpack XR path.
    GetUserFace,
    /// Collect Jetpack XR face state updates.
    CollectFaceState,
}

/// Required ordering when `ARCore` for Jetpack XR supplies face state.
///
/// Jetpack XR configures `FaceTrackingMode.BLEND_SHAPES` on its session rather than exposing the
/// native tracker handle used by `XR_ANDROID_face_tracking`.
pub const JETPACK_XR_FACE_BOOTSTRAP_ORDER: [BootstrapStep; 5] = [
    BootstrapStep::EnsureFaceTrackingPermission,
    BootstrapStep::CreateXrSession,
    BootstrapStep::ConfigureBlendShapeMode,
    BootstrapStep::GetUserFace,
    BootstrapStep::CollectFaceState,
];

/// Required ordering for native Android XR/OpenXR face-tracking startup.
pub const OPENXR_BOOTSTRAP_ORDER: [BootstrapStep; 7] = [
    BootstrapStep::EnableAndroidFaceTrackingExtension,
    BootstrapStep::QuerySystemFaceTrackingSupport,
    BootstrapStep::EnsureFaceTrackingPermission,
    BootstrapStep::CreateXrSession,
    BootstrapStep::CreateFaceTracker,
    BootstrapStep::QueryCalibrationState,
    BootstrapStep::PollFaceState,
];

/// Whether an optional capability is present.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CapabilityState {
    /// The capability cannot be used.
    Unsupported,
    /// The capability can be used.
    Supported,
}

/// Runtime-permission state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PermissionState {
    /// Permission has not been granted.
    Missing,
    /// Permission has been granted.
    Granted,
}

/// Static capability facts gathered before selecting a face-driving backend.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CapabilityReport {
    /// The runtime exposes `XR_ANDROID_face_tracking`.
    pub extension_available: CapabilityState,
    /// System properties report `supportsFaceTracking`.
    pub supports_face_tracking: CapabilityState,
    /// The app holds the dangerous `android.permission.FACE_TRACKING` runtime permission.
    pub face_tracking_permission: PermissionState,
    /// `FaceTrackingMode.BLEND_SHAPES`, or the native equivalent, configured successfully.
    pub blend_shapes_configuration: CapabilityState,
}

/// Face-driving backend selected for the current device.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BackendSelection {
    /// Use Android XR/OpenXR face tracking.
    OpenXrFaceTracking,
    /// Ask for the runtime permission before creating a tracker.
    RequestFaceTrackingPermission,
    /// Use the camera/MediaPipe fallback because native face tracking cannot run.
    MediaPipeFallback,
}

/// Selects the face-driving backend without hiding a missing-permission step.
#[must_use]
pub fn select_backend(report: &CapabilityReport) -> BackendSelection {
    if report.extension_available == CapabilityState::Unsupported
        || report.supports_face_tracking == CapabilityState::Unsupported
        || report.blend_shapes_configuration == CapabilityState::Unsupported
    {
        return BackendSelection::MediaPipeFallback;
    }
    if report.face_tracking_permission == PermissionState::Missing {
        return BackendSelection::RequestFaceTrackingPermission;
    }
    BackendSelection::OpenXrFaceTracking
}

//! Android XR/OpenXR face-driving adapters and backend policy.
//!
//! This crate contains no proprietary model or fitting logic. It encodes public `OpenXR` and
//! `AndroidX` `FaceTester` semantics so CI can test face-driving behavior without a headset.

mod adapter;
mod backend;
mod facetester;
mod projection;
mod render;
mod tracking;

pub use adapter::{
    ANDROID_XR_BLENDSHAPE_COUNT, ANDROID_XR_CONFIDENCE_REGION_COUNT, AdapterError, CanonicalBlendshape,
    CanonicalFaceFrame, FaceConfidenceRegion, adapt_android_xr,
};
pub use backend::{
    BackendSelection, BootstrapStep, CapabilityReport, CapabilityState, JETPACK_XR_FACE_BOOTSTRAP_ORDER,
    OPENXR_BOOTSTRAP_ORDER, PermissionState, select_backend,
};
pub use facetester::FaceTesterSimulator;
pub use projection::{OpenXrToGnmProjection, ProjectionError};
pub use render::{CLOSE_NEAR_FIELD_DISTANCE_M, SplatLodPath, select_near_field_path};
pub use tracking::{DriveOutput, DriveSource, FaceSample, InvalidFramePolicy, TrackingState};

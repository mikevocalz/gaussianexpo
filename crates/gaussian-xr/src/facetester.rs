use crate::adapter::{AdapterError, validate};
use crate::{
    ANDROID_XR_BLENDSHAPE_COUNT, ANDROID_XR_CONFIDENCE_REGION_COUNT, CanonicalFaceFrame, FaceSample,
    TrackingState,
};

/// Deterministic local simulation of the public `AndroidX` `FaceTester` value semantics.
///
/// This is not the `AndroidX` class and does not instantiate a Jetpack XR runtime. It mirrors the
/// documented contract used by CI: when `is_valid` is false, values must be ignored and tracking is
/// paused.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceTesterSimulator {
    blend_shape_values: [f32; ANDROID_XR_BLENDSHAPE_COUNT],
    confidence_values: [f32; ANDROID_XR_CONFIDENCE_REGION_COUNT],
    /// Whether the simulated blendshape values are valid.
    pub is_valid: bool,
}

impl Default for FaceTesterSimulator {
    fn default() -> Self {
        Self {
            blend_shape_values: [0.0; ANDROID_XR_BLENDSHAPE_COUNT],
            confidence_values: [0.0; ANDROID_XR_CONFIDENCE_REGION_COUNT],
            is_valid: false,
        }
    }
}

impl FaceTesterSimulator {
    /// Replaces the simulated blendshape values.
    ///
    /// # Errors
    /// Returns an error when the length is wrong or a value is outside `[0, 1]`.
    pub fn set_blend_shape_values(&mut self, values: &[f32]) -> Result<(), AdapterError> {
        validate("blendShapeValues", values, ANDROID_XR_BLENDSHAPE_COUNT)?;
        self.blend_shape_values.copy_from_slice(values);
        Ok(())
    }

    /// Replaces the simulated region confidence values.
    ///
    /// # Errors
    /// Returns an error when the length is wrong or a value is outside `[0, 1]`.
    pub fn set_confidence_values(&mut self, values: &[f32]) -> Result<(), AdapterError> {
        validate("confidenceValues", values, ANDROID_XR_CONFIDENCE_REGION_COUNT)?;
        self.confidence_values.copy_from_slice(values);
        Ok(())
    }

    /// Returns one deterministic sample with the documented invalid-to-paused behavior.
    #[must_use]
    pub fn sample(&self) -> FaceSample {
        let mut frame = CanonicalFaceFrame::neutral();
        frame.blendshapes.copy_from_slice(&self.blend_shape_values);
        frame.region_confidence.copy_from_slice(&self.confidence_values);
        FaceSample {
            frame,
            tracking_state: if self.is_valid { TrackingState::Tracking } else { TrackingState::Paused },
            is_valid: self.is_valid,
            sample_time: None,
        }
    }
}

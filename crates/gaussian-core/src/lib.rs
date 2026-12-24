//! Rust-first Gaussian Splatting engine foundation.
//! Rasterization and file decoding are separate milestones.

use std::ptr;

/// Current C ABI version.
pub const ABI_VERSION: u32 = 1;

/// One anisotropic 3D Gaussian in engine-local coordinates.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GaussianSplat {
    /// Center position (x, y, z).
    pub position: [f32; 3],
    /// Positive axis scales (x, y, z).
    pub scale: [f32; 3],
    /// Quaternion rotation (x, y, z, w).
    pub rotation: [f32; 4],
    /// Alpha opacity in the inclusive range [0, 1].
    pub opacity: f32,
    /// Degree-zero spherical-harmonic RGB coefficients.
    pub color_dc: [f32; 3],
}

impl GaussianSplat {
    /// Validate finite values, positive scales, opacity, and quaternion norm.
    pub fn validate(&self) -> Result<(), GaussianError> {
        if !self.position.iter().all(|v| v.is_finite())
            || !self.scale.iter().all(|v| v.is_finite())
            || !self.rotation.iter().all(|v| v.is_finite())
            || !self.color_dc.iter().all(|v| v.is_finite())
            || !self.opacity.is_finite()
        {
            return Err(GaussianError::NonFiniteValue);
        }
        if self.scale.iter().any(|v| *v <= 0.0) {
            return Err(GaussianError::InvalidScale);
        }
        if !(0.0..=1.0).contains(&self.opacity) {
            return Err(GaussianError::InvalidOpacity);
        }
        let norm_sq: f32 = self.rotation.iter().map(|v| v * v).sum();
        if !(0.99..=1.01).contains(&norm_sq) {
            return Err(GaussianError::InvalidRotation);
        }
        Ok(())
    }
}

/// Validation failures for Gaussian records.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GaussianError {
    /// At least one field contains NaN or infinity.
    NonFiniteValue,
    /// A scale component is zero or negative.
    InvalidScale,
    /// Opacity is outside [0, 1].
    InvalidOpacity,
    /// Quaternion is not approximately normalized.
    InvalidRotation,
}

/// Owned collection of validated Gaussian records.
#[derive(Debug, Default)]
pub struct GaussianCloud {
    splats: Vec<GaussianSplat>,
}

impl GaussianCloud {
    /// Create an empty cloud.
    #[must_use]
    pub fn new() -> Self { Self::default() }

    /// Number of splats currently owned by the cloud.
    #[must_use]
    pub fn len(&self) -> usize { self.splats.len() }

    /// Whether the cloud contains no splats.
    #[must_use]
    pub fn is_empty(&self) -> bool { self.splats.is_empty() }

    /// Validate and append one splat.
    pub fn push(&mut self, splat: GaussianSplat) -> Result<(), GaussianError> {
        splat.validate()?;
        self.splats.push(splat);
        Ok(())
    }
}

/// Return the C ABI version supported by this library.
#[unsafe(no_mangle)]
pub extern "C" fn gaussian_engine_abi_version() -> u32 { ABI_VERSION }

/// Allocate an empty cloud. Release it with gaussian_cloud_free.
///
/// # Safety
/// The returned pointer is uniquely owned by the caller until freed.
#[unsafe(no_mangle)]
pub extern "C" fn gaussian_cloud_new() -> *mut GaussianCloud {
    Box::into_raw(Box::new(GaussianCloud::new()))
}

/// Destroy a cloud allocated by gaussian_cloud_new.
///
/// # Safety
/// cloud must be null or a live pointer returned by gaussian_cloud_new,
/// and it must not be used after this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_cloud_free(cloud: *mut GaussianCloud) {
    if !cloud.is_null() {
        // SAFETY: upheld by this function's caller contract.
        drop(unsafe { Box::from_raw(cloud) });
    }
}

/// Return the number of splats; returns zero for a null pointer.
///
/// # Safety
/// cloud must be null or point to a live cloud returned by gaussian_cloud_new.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_cloud_count(cloud: *const GaussianCloud) -> usize {
    if cloud.is_null() { return 0; }
    // SAFETY: upheld by this function's caller contract.
    unsafe { (*cloud).len() }
}

/// Append a validated splat. Returns 0 on success, 1 for null pointers,
/// and 2 when the splat fails validation.
///
/// # Safety
/// cloud must point to a live, exclusively accessed cloud. splat must point
/// to a readable GaussianSplat for the duration of this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_cloud_push(
    cloud: *mut GaussianCloud,
    splat: *const GaussianSplat,
) -> i32 {
    if cloud.is_null() || splat.is_null() { return 1; }
    // SAFETY: pointer validity and exclusive access are caller obligations.
    let cloud = unsafe { &mut *cloud };
    // SAFETY: pointer validity is a caller obligation.
    let splat = unsafe { ptr::read(splat) };
    match cloud.push(splat) {
        Ok(()) => 0,
        Err(_) => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_splat() -> GaussianSplat {
        GaussianSplat {
            position: [0.0, 0.0, 0.0],
            scale: [0.1, 0.1, 0.1],
            rotation: [0.0, 0.0, 0.0, 1.0],
            opacity: 0.8,
            color_dc: [0.5, 0.5, 0.5],
        }
    }

    #[test]
    fn accepts_valid_splat() { assert_eq!(valid_splat().validate(), Ok(())); }

    #[test]
    fn rejects_non_positive_scale() {
        let mut splat = valid_splat();
        splat.scale[1] = 0.0;
        assert_eq!(splat.validate(), Err(GaussianError::InvalidScale));
    }

    #[test]
    fn rejects_non_normalized_rotation() {
        let mut splat = valid_splat();
        splat.rotation = [0.0, 0.0, 0.0, 0.0];
        assert_eq!(splat.validate(), Err(GaussianError::InvalidRotation));
    }

    #[test]
    fn cloud_owns_validated_records() {
        let mut cloud = GaussianCloud::new();
        cloud.push(valid_splat()).unwrap();
        assert_eq!(cloud.len(), 1);
    }
}

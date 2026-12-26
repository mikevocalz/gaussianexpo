use bytemuck::{Pod, Zeroable};
use glam::Vec3;

/// Degree-zero spherical-harmonic basis constant, `1 / (2 * sqrt(pi))`.
pub const SH_C0: f32 = 0.282_094_8;

/// One anisotropic 3D Gaussian in engine space.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GaussianSplat {
    /// Center position (x, y, z).
    pub position: [f32; 3],
    /// Standard deviation along each local axis. Linear, not logarithmic.
    pub scale: [f32; 3],
    /// Unit quaternion (x, y, z, w).
    pub rotation: [f32; 4],
    /// Opacity in `[0, 1]`, after the sigmoid.
    pub opacity: f32,
    /// Degree-zero spherical-harmonic RGB coefficients.
    pub color_dc: [f32; 3],
}

impl GaussianSplat {
    /// Checks for finite values, positive scales, opacity range and a unit quaternion.
    ///
    /// # Errors
    /// Returns the first rule the splat breaks.
    pub fn validate(&self) -> Result<(), SplatError> {
        let finite = self
            .position
            .iter()
            .chain(&self.scale)
            .chain(&self.rotation)
            .chain(&self.color_dc)
            .chain([&self.opacity])
            .all(|v| v.is_finite());
        if !finite {
            return Err(SplatError::NonFinite);
        }
        if self.scale.iter().any(|v| *v <= 0.0) {
            return Err(SplatError::Scale);
        }
        if !(0.0..=1.0).contains(&self.opacity) {
            return Err(SplatError::Opacity);
        }
        let norm_squared: f32 = self.rotation.iter().map(|v| v * v).sum();
        if !(0.99..=1.01).contains(&norm_squared) {
            return Err(SplatError::Rotation);
        }
        Ok(())
    }

    /// Display-space base colour. Values outside `[0, 1]` are kept.
    #[must_use]
    pub fn base_color(&self) -> Vec3 {
        Vec3::splat(0.5) + SH_C0 * Vec3::from(self.color_dc)
    }

    /// Converts a display-space colour to degree-zero coefficients.
    #[must_use]
    pub fn dc_from_color(color: Vec3) -> [f32; 3] {
        ((color - Vec3::splat(0.5)) / SH_C0).to_array()
    }
}

/// A rule that a splat breaks.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum SplatError {
    /// At least one field is NaN or infinite.
    #[error("splat has a non-finite value")]
    NonFinite,
    /// A scale component is zero or negative.
    #[error("splat scale must be positive")]
    Scale,
    /// Opacity is outside `[0, 1]`.
    #[error("splat opacity must be between 0 and 1")]
    Opacity,
    /// The quaternion is not normalized.
    #[error("splat rotation must be a unit quaternion")]
    Rotation,
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: GaussianSplat = GaussianSplat {
        position: [0.0; 3],
        scale: [0.1; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        opacity: 0.8,
        color_dc: [0.5; 3],
    };

    #[test]
    fn validation_names_the_broken_rule() {
        assert_eq!(VALID.validate(), Ok(()));
        let cases = [
            (GaussianSplat { position: [f32::NAN, 0.0, 0.0], ..VALID }, SplatError::NonFinite),
            (GaussianSplat { scale: [0.1, 0.0, 0.1], ..VALID }, SplatError::Scale),
            (GaussianSplat { opacity: 1.5, ..VALID }, SplatError::Opacity),
            (GaussianSplat { rotation: [0.0; 4], ..VALID }, SplatError::Rotation),
        ];
        for (splat, expected) in cases {
            assert_eq!(splat.validate(), Err(expected));
        }
    }

    #[test]
    fn base_color_round_trips() {
        let color = Vec3::new(0.2, 0.5, 0.9);
        let splat = GaussianSplat { color_dc: GaussianSplat::dc_from_color(color), ..VALID };
        assert!(splat.base_color().abs_diff_eq(color, 1e-6));
    }
}

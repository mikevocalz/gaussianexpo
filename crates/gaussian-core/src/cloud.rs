use std::collections::TryReserveError;

use glam::{Quat, Vec3};
use half::f16;

use crate::{GaussianSplat, MAX_SH_DEGREE, SplatError, sh_rest_coefficients};

/// Axis convention of a file whose format does not record one.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SourceAxes {
    /// +Y down, +Z forward. Used by COLMAP, the original 3DGS trainer and most PLY files.
    #[default]
    YDown,
    /// +Y up, +Z back. Already engine space.
    YUp,
}

/// Axis-aligned bounds of splat centers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// Smallest corner.
    pub min: Vec3,
    /// Largest corner.
    pub max: Vec3,
}

/// Validated splats plus their view-dependent colour.
#[derive(Clone, Debug, Default)]
pub struct GaussianCloud {
    splats: Vec<GaussianSplat>,
    sh_degree: u8,
    sh_rest: Vec<f16>,
}

/// Sign of each coefficient above degree zero under a half turn about X.
const HALF_TURN_X_SH: [f32; 15] = [-1., -1., 1., -1., 1., 1., -1., 1., -1., 1., -1., -1., 1., -1., 1.];

impl GaussianCloud {
    /// Creates an empty cloud that stores `sh_degree` bands, clamped to [`MAX_SH_DEGREE`].
    #[must_use]
    pub fn with_capacity(sh_degree: u8, capacity: usize) -> Self {
        let sh_degree = sh_degree.min(MAX_SH_DEGREE);
        Self {
            splats: Vec::with_capacity(capacity),
            sh_degree,
            sh_rest: Vec::with_capacity(capacity * sh_rest_coefficients(sh_degree) * 3),
        }
    }

    /// Like [`Self::with_capacity`], for a size that comes from untrusted input.
    ///
    /// # Errors
    /// Returns an error when there is not enough memory.
    pub fn try_with_capacity(sh_degree: u8, capacity: usize) -> Result<Self, TryReserveError> {
        let mut cloud = Self::with_capacity(sh_degree, 0);
        cloud.splats.try_reserve_exact(capacity)?;
        cloud
            .sh_rest
            .try_reserve_exact(capacity.saturating_mul(sh_rest_coefficients(cloud.sh_degree) * 3))?;
        Ok(cloud)
    }

    /// Bytes that a cloud of this size takes.
    #[must_use]
    pub fn size_in_bytes(sh_degree: u8, count: usize) -> usize {
        let sh_rest = sh_rest_coefficients(sh_degree.min(MAX_SH_DEGREE)) * 3 * size_of::<f16>();
        count.saturating_mul(size_of::<GaussianSplat>() + sh_rest)
    }

    /// Number of splats.
    #[must_use]
    pub fn len(&self) -> usize {
        self.splats.len()
    }

    /// Whether the cloud has no splats.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.splats.is_empty()
    }

    /// All splats, in file order.
    #[must_use]
    pub fn splats(&self) -> &[GaussianSplat] {
        &self.splats
    }

    /// Highest stored spherical-harmonic degree.
    #[must_use]
    pub fn sh_degree(&self) -> u8 {
        self.sh_degree
    }

    /// Coefficients above degree zero: splat, then coefficient, then RGB.
    #[must_use]
    pub fn sh_rest(&self) -> &[f16] {
        &self.sh_rest
    }

    /// Appends one splat. `sh_rest` holds RGB triplets for every coefficient above degree zero.
    ///
    /// # Errors
    /// Returns the rule that the splat breaks. The cloud is unchanged in that case.
    ///
    /// # Panics
    /// Panics if `sh_rest` does not have the length that the cloud's degree needs.
    pub fn push(&mut self, splat: GaussianSplat, sh_rest: &[f32]) -> Result<(), SplatError> {
        assert_eq!(sh_rest.len(), sh_rest_coefficients(self.sh_degree) * 3);
        splat.validate()?;
        if !sh_rest.iter().all(|v| v.is_finite()) {
            return Err(SplatError::NonFinite);
        }
        self.splats.push(splat);
        self.sh_rest.extend(sh_rest.iter().map(|v| f16::from_f32(*v)));
        Ok(())
    }

    /// Bounds of all splat centers, or `None` for an empty cloud.
    #[must_use]
    pub fn bounds(&self) -> Option<Bounds> {
        let first = Vec3::from(self.splats.first()?.position);
        Some(self.splats.iter().fold(Bounds { min: first, max: first }, |bounds, splat| {
            let position = Vec3::from(splat.position);
            Bounds { min: bounds.min.min(position), max: bounds.max.max(position) }
        }))
    }

    /// Converts from `axes` to engine space, including view-dependent colour.
    pub fn convert_from(&mut self, axes: SourceAxes) {
        if axes == SourceAxes::YUp {
            return;
        }
        let half_turn = Quat::from_xyzw(1.0, 0.0, 0.0, 0.0);
        for splat in &mut self.splats {
            splat.position[1] = -splat.position[1];
            splat.position[2] = -splat.position[2];
            splat.rotation = (half_turn * Quat::from_array(splat.rotation)).to_array();
        }
        let coefficients = sh_rest_coefficients(self.sh_degree);
        if coefficients == 0 {
            return;
        }
        for splat in self.sh_rest.chunks_exact_mut(coefficients * 3) {
            for (rgb, sign) in splat.as_chunks_mut::<3>().0.iter_mut().zip(HALF_TURN_X_SH) {
                for value in rgb {
                    *value = f16::from_f32(value.to_f32() * sign);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn splat(position: [f32; 3]) -> GaussianSplat {
        GaussianSplat {
            position,
            scale: [0.1; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            opacity: 1.0,
            color_dc: [0.0; 3],
        }
    }

    #[test]
    fn rejected_splats_leave_the_cloud_unchanged() {
        let mut cloud = GaussianCloud::with_capacity(1, 1);
        assert_eq!(cloud.push(splat([0.0; 3]), &[f32::NAN; 9]), Err(SplatError::NonFinite));
        assert!(cloud.is_empty() && cloud.sh_rest().is_empty());
    }

    #[test]
    fn converting_twice_is_the_identity() {
        let mut cloud = GaussianCloud::with_capacity(3, 1);
        let sh: Vec<f32> = (1_u8..=45).map(f32::from).collect();
        cloud.push(splat([1.0, 2.0, 3.0]), &sh).unwrap();
        let original = cloud.clone();
        cloud.convert_from(SourceAxes::YDown);
        assert_eq!(cloud.splats()[0].position, [1.0, -2.0, -3.0]);
        assert_ne!(cloud.sh_rest(), original.sh_rest());
        cloud.convert_from(SourceAxes::YDown);
        assert_eq!(cloud.splats()[0].position, original.splats()[0].position);
        assert_eq!(cloud.sh_rest(), original.sh_rest());
    }
}

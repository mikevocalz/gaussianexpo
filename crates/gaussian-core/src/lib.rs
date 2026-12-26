//! Gaussian splat data model, camera and depth sorting.
//!
//! Engine space is right-handed with +X right, +Y up and +Z towards the viewer,
//! in metres. This is the space SPZ stores and the space GNM meshes use.

mod camera;
mod cloud;
mod sort;
mod splat;

pub use camera::Camera;
pub use cloud::{Bounds, GaussianCloud, SourceAxes};
pub use sort::DepthSorter;
pub use splat::{GaussianSplat, SH_C0, SplatError};

pub use glam;
pub use half;

/// Highest spherical-harmonic degree the engine stores and renders.
pub const MAX_SH_DEGREE: u8 = 3;

/// Number of RGB coefficients above degree zero for `degree`.
#[must_use]
pub const fn sh_rest_coefficients(degree: u8) -> usize {
    let bands = degree as usize + 1;
    bands * bands - 1
}

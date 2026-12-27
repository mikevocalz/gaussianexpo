//! Metal and Vulkan renderer for Gaussian splats.
//!
//! Splats are sorted on the CPU, projected in a vertex shader and blended back to front.
//! Colours stay in display space, where 3DGS optimizes them, so targets are not sRGB formats.

mod image;
mod renderer;
mod surface;

pub use image::{Image, ImageRenderer};
pub use renderer::{SplatInstance, SplatRenderer};
pub use surface::{FrameOutcome, SurfaceRenderer};

/// Why rendering could not start or continue.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    /// No Metal or Vulkan adapter works with the target.
    #[error("no suitable GPU: {0}")]
    NoAdapter(#[from] wgpu::RequestAdapterError),
    /// The GPU refused to create a device.
    #[error("could not open the GPU: {0}")]
    NoDevice(#[from] wgpu::RequestDeviceError),
    /// The native view cannot be drawn to.
    #[error("could not create a drawing surface: {0}")]
    NoSurface(#[from] wgpu::CreateSurfaceError),
    /// The surface offers no format that the renderer can use.
    #[error("the drawing surface has no 8-bit linear format")]
    NoFormat,
    /// The cloud does not fit in one GPU buffer.
    #[error("{splats} splats exceed this GPU's limit of {limit}")]
    TooManySplats {
        /// Splats in the cloud.
        splats: usize,
        /// Largest cloud that fits.
        limit: usize,
    },
    /// The GPU reported an error or was lost.
    #[error("GPU failure: {0}")]
    Gpu(String),
}

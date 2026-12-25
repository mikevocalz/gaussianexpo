use std::{ffi::c_void, ptr::NonNull};

use gaussian_core::Camera;
use raw_window_handle::{AndroidDisplayHandle, AndroidNdkWindowHandle};

use crate::{RenderError, SplatRenderer, renderer::instance};

/// What happened to a frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrameOutcome {
    /// The frame was presented.
    Presented,
    /// The system had no drawable ready. Draw again on the next frame.
    Skipped,
}

/// Renders into a native view.
pub struct SurfaceRenderer {
    renderer: SplatRenderer,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    configured: bool,
}

impl SurfaceRenderer {
    /// Draws into a `CAMetalLayer`.
    ///
    /// # Errors
    /// Returns an error when the GPU cannot draw to the layer.
    ///
    /// # Safety
    /// `layer` must point to a `CAMetalLayer`. The renderer retains it.
    #[cfg(target_vendor = "apple")]
    pub unsafe fn from_metal_layer(layer: NonNull<c_void>) -> Result<Self, RenderError> {
        // SAFETY: the caller guarantees a valid layer.
        unsafe { Self::new(wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer.as_ptr())) }
    }

    /// Draws into an `ANativeWindow`.
    ///
    /// # Errors
    /// Returns an error when the GPU cannot draw to the window.
    ///
    /// # Safety
    /// `window` must stay a valid `ANativeWindow` until the renderer is dropped.
    pub unsafe fn from_android_window(window: NonNull<c_void>) -> Result<Self, RenderError> {
        // SAFETY: the caller guarantees a valid window for the renderer's lifetime.
        unsafe {
            Self::new(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(AndroidDisplayHandle::new().into()),
                raw_window_handle: AndroidNdkWindowHandle::new(window).into(),
            })
        }
    }

    /// # Safety
    /// `target` must be valid until the renderer is dropped.
    unsafe fn new(target: wgpu::SurfaceTargetUnsafe) -> Result<Self, RenderError> {
        let instance = instance();
        // SAFETY: the caller guarantees that the target outlives the surface.
        let surface = unsafe { instance.create_surface_unsafe(target) }?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))?;
        let capabilities = surface.get_capabilities(&adapter);
        let format = [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm]
            .into_iter()
            .find(|format| capabilities.formats.contains(format))
            .ok_or(RenderError::NoFormat)?;
        // `Inherit` is what Android offers. Its compositor also expects premultiplied alpha.
        let alpha_mode = [wgpu::CompositeAlphaMode::PreMultiplied, wgpu::CompositeAlphaMode::Inherit]
            .into_iter()
            .find(|mode| capabilities.alpha_modes.contains(mode))
            .unwrap_or(wgpu::CompositeAlphaMode::Auto);
        let config = surface
            .get_default_config(&adapter, 1, 1)
            .map(|config| wgpu::SurfaceConfiguration {
                format,
                alpha_mode,
                present_mode: wgpu::PresentMode::Fifo,
                ..config
            })
            .ok_or(RenderError::NoFormat)?;
        Ok(Self { renderer: SplatRenderer::new(&adapter, format)?, surface, config, configured: false })
    }

    /// The renderer, for uploading and moving splats.
    pub fn renderer(&mut self) -> &mut SplatRenderer {
        &mut self.renderer
    }

    /// Sets the drawable size in pixels. Zero sizes are ignored.
    pub fn resize(&mut self, width: u32, height: u32) {
        let largest = self.renderer.device().limits().max_texture_dimension_2d;
        let (width, height) = (width.min(largest), height.min(largest));
        if width > 0 && height > 0 && (width, height) != (self.config.width, self.config.height) {
            self.config.width = width;
            self.config.height = height;
            self.configured = false;
        }
    }

    /// Drawable size in pixels.
    #[must_use]
    pub fn size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
    }

    /// Fails if the GPU has failed since the renderer was created.
    ///
    /// # Errors
    /// Returns the first GPU error. The renderer must then be recreated.
    pub fn check(&self) -> Result<(), RenderError> {
        self.renderer.check()
    }

    /// Draws and presents one frame over `background`, a straight-alpha colour.
    ///
    /// # Errors
    /// Returns an error when the GPU fails. The renderer must then be recreated.
    pub fn render(&mut self, camera: &Camera, background: [f32; 4]) -> Result<FrameOutcome, RenderError> {
        self.check()?;
        if !self.configured {
            self.surface.configure(self.renderer.device(), &self.config);
            self.configured = true;
        }
        let texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => texture,
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                self.configured = false;
                texture
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.configured = false;
                return Ok(FrameOutcome::Skipped);
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                return Err(RenderError::Gpu("the drawing surface was lost".into()));
            }
            _ => return Ok(FrameOutcome::Skipped),
        };
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.renderer.draw(&view, self.size(), camera, background);
        self.renderer.queue().present(texture);
        self.check()?;
        Ok(FrameOutcome::Presented)
    }
}

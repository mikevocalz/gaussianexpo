use gaussian_core::Camera;

use crate::{RenderError, SplatRenderer, renderer::instance};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// A rendered frame: premultiplied RGBA, 8 bits per channel, top row first.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes.
    pub pixels: Vec<u8>,
}

impl Image {
    /// Colour at a pixel counted from the top left.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * self.width + x) * 4) as usize;
        [self.pixels[at], self.pixels[at + 1], self.pixels[at + 2], self.pixels[at + 3]]
    }
}

/// Renders without a window.
pub struct ImageRenderer {
    renderer: SplatRenderer,
}

impl ImageRenderer {
    /// Opens the default GPU.
    ///
    /// # Errors
    /// Returns an error when there is no Metal or Vulkan device.
    pub fn new() -> Result<Self, RenderError> {
        let adapter =
            pollster::block_on(instance().request_adapter(&wgpu::RequestAdapterOptions::default()))?;
        Ok(Self { renderer: SplatRenderer::new(&adapter, FORMAT)? })
    }

    /// The renderer, for uploading and moving splats.
    pub fn renderer(&mut self) -> &mut SplatRenderer {
        &mut self.renderer
    }

    /// Draws one frame over `background`, a straight-alpha colour, and reads it back.
    ///
    /// # Errors
    /// Returns an error when the GPU fails.
    pub fn render(
        &mut self,
        width: u32,
        height: u32,
        camera: &Camera,
        background: [f32; 4],
    ) -> Result<Image, RenderError> {
        let extent = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let texture = self.renderer.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("image"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.renderer.draw(&view, [width, height], camera, background);

        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let device = self.renderer.device();
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            extent,
        );
        self.renderer.queue().submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |_| {});
        let failed = |error: &dyn std::fmt::Display| RenderError::Gpu(error.to_string());
        device.poll(wgpu::PollType::wait_indefinitely()).map_err(|error| failed(&error))?;
        self.renderer.check()?;
        let mapped = buffer.get_mapped_range(..).map_err(|error| failed(&error))?;
        let pixels =
            mapped.chunks_exact(row as usize).flat_map(|r| &r[..width as usize * 4]).copied().collect();
        Ok(Image { width, height, pixels })
    }
}

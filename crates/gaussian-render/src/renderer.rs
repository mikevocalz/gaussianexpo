use std::sync::{Arc, Mutex, PoisonError};

use bytemuck::{Pod, Zeroable};
use gaussian_core::{Camera, DepthSorter, GaussianCloud, glam::Mat4, sh_rest_coefficients};

use crate::RenderError;

/// The part of a splat that changes when a persona moves.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct SplatInstance {
    /// Center in engine space.
    pub position: [f32; 3],
    /// Opacity in `[0, 1]`. Zero hides the splat.
    pub opacity: f32,
    /// Unit quaternion (x, y, z, w).
    pub rotation: [f32; 4],
    /// Standard deviation along each local axis.
    pub scale: [f32; 3],
    /// Unused. Matches WGSL alignment.
    pub padding: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Material {
    rotation: [f32; 4],
    color: [f32; 3],
    padding: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameUniform {
    view: [f32; 16],
    projection: [f32; 16],
    eye: [f32; 3],
    sh_degree: u32,
    viewport: [f32; 2],
    sh_stride: u32,
    padding: u32,
}

struct Buffers {
    instances: wgpu::Buffer,
    order: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    sh_degree: u8,
}

/// Draws one cloud into any 8-bit colour target.
pub struct SplatRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    buffers: Option<Buffers>,
    instances: Vec<SplatInstance>,
    sorter: DepthSorter,
    /// View that `order` was sorted for. `None` after splats move.
    sorted_view: Option<Mat4>,
    visible: u32,
    failure: Arc<Mutex<Option<String>>>,
}

/// Number of `u32` words that hold one splat's coefficients.
fn sh_stride(degree: u8) -> usize {
    (sh_rest_coefficients(degree) * 3).div_ceil(2)
}

impl SplatRenderer {
    pub(crate) fn new(adapter: &wgpu::Adapter, format: wgpu::TextureFormat) -> Result<Self, RenderError> {
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("gaussian-render"),
            required_limits: adapter.limits(),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))?;
        // Without a handler, wgpu panics on GPU errors, which would take the app down.
        let failure = Arc::new(Mutex::new(None));
        let report = |failure: &Arc<Mutex<Option<String>>>, message: String| {
            failure.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert(message);
        };
        let on_error = Arc::clone(&failure);
        device.on_uncaptured_error(Arc::new(move |error| report(&on_error, error.to_string())));
        let on_lost = Arc::clone(&failure);
        device.set_device_lost_callback(move |reason, message| {
            if reason != wgpu::DeviceLostReason::Destroyed {
                report(&on_lost, message);
            }
        });

        let storage = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("splats"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    ..storage(0)
                },
                storage(1),
                storage(2),
                storage(3),
                storage(4),
            ],
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("splats.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("splats"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("splats"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            device,
            queue,
            layout,
            pipeline,
            uniform,
            buffers: None,
            instances: Vec::new(),
            sorter: DepthSorter::default(),
            sorted_view: None,
            visible: 0,
            failure,
        })
    }

    pub(crate) fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub(crate) fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// The first GPU error since the renderer was created, if any.
    pub(crate) fn check(&self) -> Result<(), RenderError> {
        match &*self.failure.lock().unwrap_or_else(PoisonError::into_inner) {
            Some(message) => Err(RenderError::Gpu(message.clone())),
            None => Ok(()),
        }
    }

    /// Checks whether the cloud can fit before changing the active scene.
    ///
    /// # Errors
    /// Returns an error when the cloud cannot fit even without view-dependent colour.
    pub fn validate_cloud_size(&self, splats: usize) -> Result<(), RenderError> {
        Self::validate_cloud_size_for(splats, self.binding_byte_limit())
    }

    fn binding_byte_limit(&self) -> usize {
        let limits = self.device.limits();
        limits.max_storage_buffer_binding_size.min(limits.max_buffer_size) as usize
    }

    fn validate_cloud_size_for(splats: usize, binding_byte_limit: usize) -> Result<(), RenderError> {
        let limit = binding_byte_limit / size_of::<SplatInstance>();
        if splats > limit { Err(RenderError::TooManySplats { splats, limit }) } else { Ok(()) }
    }

    /// Uploads a cloud in its original placement, replacing the previous one.
    ///
    /// View-dependent colour is reduced to the highest degree that fits the GPU's buffer limit.
    ///
    /// # Errors
    /// Returns an error when the cloud does not fit even without view-dependent colour.
    pub fn set_cloud(&mut self, cloud: &GaussianCloud) -> Result<(), RenderError> {
        self.set_cloud_with_limit(cloud, self.binding_byte_limit())
    }

    fn set_cloud_with_limit(&mut self, cloud: &GaussianCloud, largest: usize) -> Result<(), RenderError> {
        // Reject oversized replacements without disturbing the existing render state.
        Self::validate_cloud_size_for(cloud.len(), largest)?;
        self.buffers = None;
        self.sorted_view = None;
        self.visible = 0;
        if cloud.is_empty() {
            self.instances = Vec::new();
            self.sorter = DepthSorter::default();
            return Ok(());
        }
        self.instances.clear();
        let sh_degree = (0..=cloud.sh_degree())
            .rev()
            .find(|degree| sh_stride(*degree) * 4 * cloud.len() <= largest)
            .unwrap_or(0);

        let stored = sh_rest_coefficients(cloud.sh_degree()) * 3;
        let kept = sh_rest_coefficients(sh_degree) * 3;
        // A binding cannot be empty, so a cloud without coefficients still gets one word.
        let mut sh_rest = vec![0_u16; (sh_stride(sh_degree) * 2 * cloud.len()).max(2)];
        if kept > 0 {
            let source: &[u16] = bytemuck::cast_slice(cloud.sh_rest());
            let rows = sh_rest.chunks_exact_mut(sh_stride(sh_degree) * 2);
            for (row, source) in rows.zip(source.chunks_exact(stored)) {
                row[..kept].copy_from_slice(&source[..kept]);
            }
        }
        let materials: Vec<Material> = cloud
            .splats()
            .iter()
            .map(|splat| Material {
                rotation: splat.rotation,
                color: splat.base_color().to_array(),
                padding: 0.0,
            })
            .collect();
        self.instances.extend(cloud.splats().iter().map(|splat| SplatInstance {
            position: splat.position,
            opacity: splat.opacity,
            rotation: splat.rotation,
            scale: splat.scale,
            padding: 0.0,
        }));

        let instances = self.storage("instances", bytemuck::cast_slice(&self.instances));
        let materials = self.storage("materials", bytemuck::cast_slice(&materials));
        let sh_rest = self.storage("sh_rest", bytemuck::cast_slice(&sh_rest));
        let order = self.storage("order", bytemuck::cast_slice(&vec![0_u32; cloud.len()]));
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("splats"),
            layout: &self.layout,
            entries: &[&self.uniform, &instances, &materials, &sh_rest, &order]
                .iter()
                .enumerate()
                .map(|(binding, buffer)| wgpu::BindGroupEntry {
                    binding: binding as u32,
                    resource: buffer.as_entire_binding(),
                })
                .collect::<Vec<_>>(),
        });
        self.buffers = Some(Buffers { instances, order, bind_group, sh_degree });
        Ok(())
    }

    fn storage(&self, label: &str, contents: &[u8]) -> wgpu::Buffer {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: contents.len() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, contents);
        buffer
    }

    /// Moves the splats of the current cloud. `update` receives them in cloud order.
    pub fn update_instances(&mut self, update: impl FnOnce(&mut [SplatInstance])) {
        update(&mut self.instances);
        self.sorted_view = None;
        if let Some(buffers) = &self.buffers {
            self.queue.write_buffer(&buffers.instances, 0, bytemuck::cast_slice(&self.instances));
        }
    }

    /// Clears `target` to a premultiplied colour and draws the cloud over it.
    pub(crate) fn draw(
        &mut self,
        target: &wgpu::TextureView,
        size: [u32; 2],
        camera: &Camera,
        background: [f32; 4],
    ) {
        if let Some(buffers) = &self.buffers {
            if self.sorted_view != Some(camera.view) {
                let positions = self.instances.iter().map(|instance| instance.position);
                let order = self.sorter.sort(&camera.view, positions);
                self.visible = order.len() as u32;
                self.queue.write_buffer(&buffers.order, 0, bytemuck::cast_slice(order));
                self.sorted_view = Some(camera.view);
            }
            let uniform = FrameUniform {
                view: camera.view.to_cols_array(),
                projection: camera.projection.to_cols_array(),
                eye: camera.eye().to_array(),
                sh_degree: u32::from(buffers.sh_degree),
                viewport: size.map(|v| v as f32),
                sh_stride: sh_stride(buffers.sh_degree) as u32,
                padding: 0,
            };
            self.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        }

        let [r, g, b, a] = background.map(f64::from);
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("splats"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: r * a, g: g * a, b: b * a, a }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if let Some(buffers) = &self.buffers {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &buffers.bind_group, &[]);
                pass.draw(0..4, 0..self.visible);
            }
        }
        self.queue.submit([encoder.finish()]);
    }
}

/// Opens an instance for the backends that this crate ships.
pub(crate) fn instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::METAL | wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gaussian_core::GaussianSplat;

    #[test]
    fn oversized_cloud_keeps_previous_state_and_clear_releases_instances() {
        let adapter =
            pollster::block_on(instance().request_adapter(&wgpu::RequestAdapterOptions::default())).unwrap();
        let mut renderer = SplatRenderer::new(&adapter, wgpu::TextureFormat::Rgba8Unorm).unwrap();
        let mut cloud = GaussianCloud::default();
        let splat = GaussianSplat {
            position: [0.0, 0.0, -1.0],
            scale: [0.3; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            opacity: 1.0,
            color_dc: [0.0; 3],
        };
        cloud.push(splat, &[]).unwrap();
        let one = size_of::<SplatInstance>();
        renderer.set_cloud_with_limit(&cloud, one).unwrap();
        cloud.push(splat, &[]).unwrap();
        assert!(matches!(
            renderer.set_cloud_with_limit(&cloud, one),
            Err(RenderError::TooManySplats { splats: 2, limit: 1 })
        ));
        assert_eq!(renderer.instances.len(), 1);
        assert!(renderer.buffers.is_some());
        let mut next = GaussianCloud::default();
        next.push(GaussianSplat { position: [1.0, 0.0, -2.0], ..splat }, &[]).unwrap();
        renderer.set_cloud_with_limit(&next, one).unwrap();
        assert_eq!(renderer.instances[0].position, [1.0, 0.0, -2.0]);
        assert!(renderer.instances.capacity() > 0);
        renderer.set_cloud(&GaussianCloud::default()).unwrap();
        assert_eq!(renderer.instances.capacity(), 0);
        assert_eq!(renderer.visible, 0);
        assert!(renderer.buffers.is_none());
    }
}

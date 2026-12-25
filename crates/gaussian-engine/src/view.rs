use std::sync::Arc;

use gaussian_core::{
    Camera,
    glam::{Mat4, Vec3, Vec4},
};
use gaussian_render::{FrameOutcome, RenderError, SurfaceRenderer};

use crate::{Scene, SceneSync};

/// Camera parameters that do not depend on the view's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lens {
    pub eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub vertical_fov: f32,
    pub near: f32,
    pub far: f32,
}

impl Lens {
    pub fn camera(&self, [width, height]: [u32; 2]) -> Option<Camera> {
        let aspect = width as f32 / height as f32;
        Camera::look_at(self.eye, self.target, self.up, self.vertical_fov, aspect, self.near, self.far)
    }

    /// Faces the front of `scene` from far enough to see all of it.
    pub fn framing(scene: &Scene) -> Self {
        let bounds = scene.placed_bounds();
        let radius = (bounds.min.distance(bounds.max) * 0.5).max(1e-3);
        let target = bounds.min.midpoint(bounds.max);
        let vertical_fov = 0.7_f32;
        let distance = radius / (vertical_fov * 0.5).sin();
        Self {
            eye: target + Vec3::Z * distance,
            target,
            up: Vec3::Y,
            vertical_fov,
            near: distance * 0.01,
            far: distance + radius * 4.0,
        }
    }
}

/// What a call to [`View::render`] did.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RenderOutcome {
    /// A new frame was presented.
    Presented,
    /// Nothing changed since the last frame.
    Unchanged,
    /// No drawable was ready. The frame is still pending.
    Skipped,
}

/// A scene shown in a native view.
pub struct View {
    surface: SurfaceRenderer,
    sync: SceneSync,
    scene: Option<Arc<Scene>>,
    lens: Option<Lens>,
    background: Vec4,
    dirty: bool,
}

impl View {
    /// Shows nothing until a scene is set.
    #[must_use]
    pub fn new(surface: SurfaceRenderer) -> Self {
        Self {
            surface,
            sync: SceneSync::default(),
            scene: None,
            lens: None,
            background: Vec4::ZERO,
            dirty: true,
        }
    }

    /// Sets the drawable size in pixels.
    pub fn resize(&mut self, width: u32, height: u32) {
        let size = self.surface.size();
        self.surface.resize(width, height);
        self.dirty |= size != self.surface.size();
    }

    /// Sets or clears the scene.
    pub fn set_scene(&mut self, scene: Option<Arc<Scene>>) {
        self.dirty = true;
        self.scene = scene;
    }

    /// Sets the camera, or returns to automatic framing.
    pub(crate) fn set_lens(&mut self, lens: Option<Lens>) {
        self.dirty |= self.lens != lens;
        self.lens = lens;
    }

    /// Sets the colour behind the splats, with straight alpha.
    pub fn set_background(&mut self, background: Vec4) {
        self.dirty |= self.background != background;
        self.background = background;
    }

    /// Draws a frame if anything changed.
    ///
    /// # Errors
    /// Returns an error when the GPU fails. The view must then be recreated.
    pub fn render(&mut self) -> Result<RenderOutcome, RenderError> {
        // A still scene draws nothing, so this is where a late GPU error would be seen.
        self.surface.check()?;
        self.dirty |= self.sync.sync(self.surface.renderer(), self.scene.as_deref())?;
        if !self.dirty {
            return Ok(RenderOutcome::Unchanged);
        }
        let camera = self
            .lens
            .or_else(|| self.scene.as_deref().map(Lens::framing))
            .and_then(|lens| lens.camera(self.surface.size()))
            .unwrap_or(Camera { view: Mat4::IDENTITY, projection: Mat4::IDENTITY });
        match self.surface.render(&camera, self.background.to_array())? {
            FrameOutcome::Presented => {
                self.dirty = false;
                Ok(RenderOutcome::Presented)
            }
            FrameOutcome::Skipped => Ok(RenderOutcome::Skipped),
        }
    }
}

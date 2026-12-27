use std::sync::Arc;

use gaussian_core::{
    Bounds, Camera,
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
    pub fn framing(bounds: Bounds, [width, height]: [u32; 2]) -> Self {
        let radius = (bounds.min.distance(bounds.max) * 0.5).max(1e-3);
        let target = bounds.min.midpoint(bounds.max);
        let vertical_fov = 0.7_f32;
        let vertical_half_angle = vertical_fov * 0.5;
        let aspect = width as f32 / height as f32;
        let horizontal_half_angle = (vertical_half_angle.tan() * aspect).atan();
        let distance = radius / vertical_half_angle.min(horizontal_half_angle).sin();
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
    ///
    /// # Errors
    /// Returns an error if the new scene cannot fit on this GPU; the current scene stays active.
    pub fn set_scene(&mut self, scene: Option<Arc<Scene>>) -> Result<(), RenderError> {
        if let Some(scene) = &scene {
            self.surface.renderer().validate_cloud_size(scene.cloud().len())?;
        }
        self.dirty = true;
        self.scene = scene;
        Ok(())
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
        let size = self.surface.size();
        let camera = self
            .lens
            .or_else(|| self.scene.as_deref().map(|scene| Lens::framing(scene.placed_bounds(), size)))
            .and_then(|lens| lens.camera(size))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_framing_fits_bounds_after_resizing_to_portrait() {
        let bounds = Bounds { min: Vec3::new(-1.0, -0.2, -0.1), max: Vec3::new(1.0, 0.2, 0.1) };
        let landscape = [800, 400];
        let portrait = [400, 800];
        assert!(Lens::framing(bounds, portrait).eye.z > Lens::framing(bounds, landscape).eye.z);
        for size in [landscape, portrait] {
            let camera = Lens::framing(bounds, size).camera(size).unwrap();
            for x in [bounds.min.x, bounds.max.x] {
                for y in [bounds.min.y, bounds.max.y] {
                    for z in [bounds.min.z, bounds.max.z] {
                        let p = camera.projection * camera.view * Vec4::new(x, y, z, 1.0);
                        assert!(p.w > 0.0 && p.x.abs() < p.w && p.y.abs() < p.w, "{size:?} {p:?}");
                        assert!(p.z >= 0.0 && p.z <= p.w, "{size:?} {p:?}");
                    }
                }
            }
        }
    }
}

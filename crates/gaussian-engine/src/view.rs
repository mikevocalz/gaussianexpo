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
    /// No drawable was ready, or the GPU was just recreated. The frame is still pending.
    Skipped,
    /// The GPU was lost and could not be recreated. Nothing is drawn until the scene changes.
    Stopped,
}

/// What to do after a GPU failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Step {
    /// Open a new surface on the same target.
    Recreate,
    /// Stop drawing and report the failure.
    Stop,
}

/// Recreates the GPU once per failure. Another failure before a frame is presented stops the view
/// until the scene changes.
#[derive(Debug, Default)]
struct Recovery {
    recreated: bool,
}

impl Recovery {
    fn failed(&mut self) -> Step {
        if std::mem::replace(&mut self.recreated, true) { Step::Stop } else { Step::Recreate }
    }

    fn presented(&mut self) {
        self.recreated = false;
    }

    fn scene_changed(&mut self) {
        self.recreated = false;
    }
}

/// Opens a surface on the view's native target. Called again to recover from a lost GPU.
pub type OpenSurface = Box<dyn FnMut() -> Result<SurfaceRenderer, RenderError>>;

/// A scene shown in a native view.
pub struct View {
    open: OpenSurface,
    /// `None` while stopped after a lost GPU.
    surface: Option<SurfaceRenderer>,
    recovery: Recovery,
    size: [u32; 2],
    sync: SceneSync,
    scene: Option<Arc<Scene>>,
    lens: Option<Lens>,
    background: Vec4,
    dirty: bool,
}

impl View {
    /// Opens a surface with `open`, which is kept to recover from a lost GPU. Shows nothing until
    /// a scene is set.
    ///
    /// # Errors
    /// Returns the error from `open`.
    pub fn new(mut open: OpenSurface) -> Result<Self, RenderError> {
        let surface = open()?;
        Ok(Self {
            size: surface.size(),
            open,
            surface: Some(surface),
            recovery: Recovery::default(),
            sync: SceneSync::default(),
            scene: None,
            lens: None,
            background: Vec4::ZERO,
            dirty: true,
        })
    }

    /// Sets the drawable size in pixels.
    pub fn resize(&mut self, width: u32, height: u32) {
        let Some(surface) = &mut self.surface else {
            self.size = [width, height];
            return;
        };
        surface.resize(width, height);
        self.dirty |= self.size != surface.size();
        self.size = surface.size();
    }

    /// Sets or clears the scene. A stopped view first tries to open a new surface.
    ///
    /// # Errors
    /// Returns an error if the new scene cannot fit on this GPU, or a stopped view still cannot open
    /// one. The current scene stays active.
    pub fn set_scene(&mut self, scene: Option<Arc<Scene>>) -> Result<(), RenderError> {
        if self.surface.is_none() {
            self.recovery.scene_changed();
            self.reopen()?;
        }
        if let (Some(scene), Some(surface)) = (&scene, &mut self.surface) {
            surface.renderer().validate_cloud_size(scene.cloud().len())?;
        }
        self.dirty = true;
        self.scene = scene;
        Ok(())
    }

    /// Replaces the surface, keeping the scene, camera, background and size.
    fn reopen(&mut self) -> Result<(), RenderError> {
        self.surface = None;
        let mut surface = (self.open)()?;
        let [width, height] = self.size;
        surface.resize(width, height);
        if let Some(scene) = &self.scene {
            surface.renderer().validate_cloud_size(scene.cloud().len())?;
        }
        self.sync = SceneSync::default();
        self.dirty = true;
        self.surface = Some(surface);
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

    /// Draws a frame if anything changed. When the GPU fails, opens a new surface once and returns
    /// [`RenderOutcome::Skipped`].
    ///
    /// # Errors
    /// Returns the GPU error if recreating fails too, or the new surface fails before presenting a
    /// frame. The view then returns [`RenderOutcome::Stopped`] until the scene changes.
    pub fn render(&mut self) -> Result<RenderOutcome, RenderError> {
        if self.surface.is_none() {
            return Ok(RenderOutcome::Stopped);
        }
        match self.draw() {
            Ok(outcome) => {
                if outcome == RenderOutcome::Presented {
                    self.recovery.presented();
                }
                Ok(outcome)
            }
            Err(error) => {
                self.surface = None;
                match self.recovery.failed() {
                    Step::Recreate => self.reopen().map(|()| RenderOutcome::Skipped),
                    Step::Stop => Err(error),
                }
            }
        }
    }

    fn draw(&mut self) -> Result<RenderOutcome, RenderError> {
        let surface = self.surface.as_mut().expect("draw is only called with a surface");
        // A still scene draws nothing, so this is where a late GPU error would be seen.
        surface.check()?;
        self.dirty |= self.sync.sync(surface.renderer(), self.scene.as_deref())?;
        if !self.dirty {
            return Ok(RenderOutcome::Unchanged);
        }
        let size = surface.size();
        let camera = self
            .lens
            .or_else(|| self.scene.as_deref().map(|scene| Lens::framing(scene.placed_bounds(), size)))
            .and_then(|lens| lens.camera(size))
            .unwrap_or(Camera { view: Mat4::IDENTITY, projection: Mat4::IDENTITY });
        match surface.render(&camera, self.background.to_array())? {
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

    #[test]
    fn up_rolls_the_camera() {
        let lens = |up| Lens {
            eye: Vec3::new(0.0, 5.0, 0.0),
            target: Vec3::ZERO,
            up,
            vertical_fov: 1.0,
            near: 0.1,
            far: 10.0,
        };
        let camera = lens(Vec3::Z).camera([100, 100]).unwrap();
        let p = camera.projection * camera.view * Vec4::new(0.0, 0.0, 1.0, 1.0);
        assert!(p.y / p.w > 0.1 && (p.x / p.w).abs() < 1e-5, "{p:?}");
        assert!(lens(Vec3::Y).camera([100, 100]).is_none(), "up along the view direction");
    }

    #[test]
    fn a_gpu_failure_recreates_once_and_then_stops_until_the_scene_changes() {
        let mut recovery = Recovery::default();
        assert_eq!(recovery.failed(), Step::Recreate);
        assert_eq!(recovery.failed(), Step::Stop);
        assert_eq!(recovery.failed(), Step::Stop);
        recovery.scene_changed();
        assert_eq!(recovery.failed(), Step::Recreate);
        assert_eq!(recovery.failed(), Step::Stop);
    }

    #[test]
    fn a_presented_frame_allows_one_more_recreation() {
        let mut recovery = Recovery::default();
        assert_eq!(recovery.failed(), Step::Recreate);
        recovery.presented();
        assert_eq!(recovery.failed(), Step::Recreate);
        assert_eq!(recovery.failed(), Step::Stop);
    }
}

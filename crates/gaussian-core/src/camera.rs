use glam::{
    Mat4, Vec3,
    camera::rh::{proj::directx::perspective, view::look_at_mat4},
};

/// A perspective camera. `view` maps engine space to a view space that looks down -Z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// World-to-view transform.
    pub view: Mat4,
    /// View-to-clip transform with depth in `[0, 1]`. May be off-centre, as in headset eyes.
    pub projection: Mat4,
}

impl Camera {
    /// Builds a symmetric camera, or `None` when the parameters describe no valid view.
    #[must_use]
    pub fn look_at(
        eye: Vec3,
        target: Vec3,
        up: Vec3,
        vertical_fov: f32,
        aspect: f32,
        near: f32,
        far: f32,
    ) -> Option<Self> {
        let forward = (target - eye).try_normalize()?;
        let right = forward.cross(up.try_normalize()?);
        let valid_lens = vertical_fov > 0.0
            && vertical_fov < std::f32::consts::PI
            && aspect > 0.0
            && aspect.is_finite()
            && near > 0.0
            && far > near
            && far.is_finite();
        if !valid_lens || right.length_squared() < 1e-8 || !eye.is_finite() {
            return None;
        }
        Some(Self {
            view: look_at_mat4(eye, target, up),
            projection: perspective(vertical_fov, aspect, near, far),
        })
    }

    /// Camera position in engine space.
    #[must_use]
    pub fn eye(&self) -> Vec3 {
        self.view.inverse().w_axis.truncate()
    }
}

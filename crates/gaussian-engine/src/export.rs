//! Posed splats for renderers outside this library, such as an XR engine's own splat pass.

use std::sync::Arc;

use gaussian_core::glam::{Quat, Vec3};

use crate::scene::{Scene, Stamp};

/// One splat placed in the world: 64 bytes, laid out for a GPU storage buffer (`std430`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorldSplat {
    /// Center in world space, in metres.
    pub position: [f32; 3],
    /// Always zero.
    pub reserved: f32,
    /// Standard deviation along each local axis, in metres. Linear, not logarithmic.
    pub scale: [f32; 3],
    /// Opacity in `[0, 1]`.
    pub opacity: f32,
    /// Unit quaternion (x, y, z, w).
    pub rotation: [f32; 4],
    /// Degree-zero colour premultiplied by opacity: (r·a, g·a, b·a, a).
    pub color: [f32; 4],
}

/// Where a scene stands in the world. Engine and world space are both +Y up, +Z back, in metres.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldPlacement {
    /// Where the scene's origin goes.
    pub position: [f32; 3],
    /// Uniform scale. Must be positive.
    pub scale: f32,
    /// Unit quaternion (x, y, z, w).
    pub rotation: [f32; 4],
}

impl Default for WorldPlacement {
    fn default() -> Self {
        Self { position: [0.0; 3], scale: 1.0, rotation: [0.0, 0.0, 0.0, 1.0] }
    }
}

/// Why [`SplatExport::write`] refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ExportError {
    /// The placement is not finite, its scale is not positive or its rotation is not a unit quaternion.
    #[error("the placement needs finite values, a positive scale and a unit rotation")]
    Placement,
    /// The scene is not attached to a rig, so it has no expression.
    #[error("the scene is not bound to a rig")]
    Unbound,
    /// The output holds fewer values than it needs.
    #[error("the output holds {capacity} values but needs {needed}")]
    TooSmall {
        /// Values the output holds.
        capacity: usize,
        /// Values it needs.
        needed: usize,
    },
}

/// Writes a scene's posed splats into a caller's buffer, skipping frames where nothing moved.
///
/// It keeps the scene alive. It solves the scene's driver, like a view that shows the scene.
#[derive(Debug)]
pub struct SplatExport {
    scene: Arc<Scene>,
    colors: Vec<Vec3>,
    written: Option<(Stamp, WorldPlacement)>,
}

impl SplatExport {
    /// Starts exporting `scene`.
    #[must_use]
    pub fn new(scene: Arc<Scene>) -> Self {
        let colors = scene.cloud().splats().iter().map(|splat| splat.base_color().max(Vec3::ZERO)).collect();
        Self { scene, colors, written: None }
    }

    /// Splats that every write fills.
    #[must_use]
    pub fn splat_count(&self) -> usize {
        self.colors.len()
    }

    /// Makes the next write fill the output even if nothing changed, for example into a new buffer.
    pub fn invalidate(&mut self) {
        self.written = None;
    }

    /// Fills the first [`splat_count`](Self::splat_count) entries of `out`, unless the scene, its pose
    /// and `placement` are all unchanged since the last write. Returns whether it wrote.
    ///
    /// # Errors
    /// Returns an error, and writes nothing, when the placement is invalid or `out` is too small.
    pub fn write(&mut self, placement: &WorldPlacement, out: &mut [WorldSplat]) -> Result<bool, ExportError> {
        let (offset, rotation, scale) = check(placement)?;
        let needed = self.splat_count();
        if out.len() < needed {
            return Err(ExportError::TooSmall { capacity: out.len(), needed });
        }
        let Self { scene, colors, written } = self;
        Ok(scene.pose(|stamp, posed| {
            if *written == Some((stamp, *placement)) {
                return false;
            }
            for ((slot, splat), color) in out.iter_mut().zip(posed.splats()).zip(colors.iter()) {
                let alpha = splat.opacity;
                *slot = WorldSplat {
                    position: (offset + rotation * (splat.position * scale)).to_array(),
                    reserved: 0.0,
                    scale: (splat.scale * scale).to_array(),
                    opacity: alpha,
                    rotation: (rotation * splat.rotation).normalize().to_array(),
                    color: [color.x * alpha, color.y * alpha, color.z * alpha, alpha],
                };
            }
            *written = Some((stamp, *placement));
            true
        }))
    }

    /// Copies the bound rig's expression coefficients, after its driver solved, into `out`, for a
    /// renderer that deforms the splats itself. Returns how many it copied. On `head-v4` they are
    /// the 68 `OpenXR` face channels in order.
    ///
    /// # Errors
    /// Returns an error, and writes nothing, when the scene is unbound or `out` is too small.
    pub fn expression(&self, out: &mut [f32]) -> Result<usize, ExportError> {
        self.scene.pose(|_, posed| {
            let expression = posed.expression().ok_or(ExportError::Unbound)?;
            let capacity = out.len();
            let target = out
                .get_mut(..expression.len())
                .ok_or(ExportError::TooSmall { capacity, needed: expression.len() })?;
            target.copy_from_slice(expression);
            Ok(expression.len())
        })
    }
}

fn check(placement: &WorldPlacement) -> Result<(Vec3, Quat, f32), ExportError> {
    let position = Vec3::from(placement.position);
    let rotation = Quat::from_array(placement.rotation);
    let valid = position.is_finite()
        && placement.scale.is_finite()
        && placement.scale > 0.0
        && rotation.is_finite()
        && (rotation.length() - 1.0).abs() <= 1e-3;
    if valid { Ok((position, rotation.normalize(), placement.scale)) } else { Err(ExportError::Placement) }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use gaussian_gnm::{Alignment, Region};

    use super::*;
    use crate::{
        Frame, Rig,
        testing::{cloud, pack},
    };

    fn export() -> (SplatExport, Vec<WorldSplat>) {
        let export = SplatExport::new(Arc::new(Scene::new(cloud(), 0).unwrap()));
        let out = vec![WorldSplat::default(); export.splat_count()];
        (export, out)
    }

    fn bound() -> (Arc<Scene>, Arc<Rig>, u64) {
        let scene = Arc::new(Scene::new(cloud(), 0).unwrap());
        let rig = Arc::new(Rig::from_pack(&pack([0; 3])).unwrap());
        let ticket = scene.bind(Arc::clone(&rig), Alignment::default()).unwrap().ticket;
        (scene, rig, ticket)
    }

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        Vec3::from(a).abs_diff_eq(Vec3::from(b), 1e-5)
    }

    #[test]
    fn an_unbound_scene_is_written_as_decoded_with_premultiplied_colour() {
        let (mut export, mut out) = export();
        assert!(export.write(&WorldPlacement::default(), &mut out).unwrap());
        let source = cloud();
        for (written, splat) in out.iter().zip(source.splats()) {
            assert!(close(written.position, splat.position));
            assert!(close(written.scale, splat.scale));
            assert_eq!(written.opacity.to_bits(), splat.opacity.to_bits());
            let color = splat.base_color();
            assert!(close(
                [written.color[0], written.color[1], written.color[2]],
                (color * splat.opacity).to_array()
            ));
            assert_eq!(written.color[3].to_bits(), splat.opacity.to_bits());
            assert_eq!(written.reserved.to_bits(), 0);
        }
    }

    #[test]
    fn the_placement_moves_turns_and_scales_every_splat() {
        let (mut export, mut out) = export();
        let turn = Quat::from_rotation_y(FRAC_PI_2);
        let placement = WorldPlacement { position: [0.0, 1.5, -1.5], scale: 2.0, rotation: turn.to_array() };
        export.write(&placement, &mut out).unwrap();
        let source = cloud();
        for (written, splat) in out.iter().zip(source.splats()) {
            let expected = Vec3::new(0.0, 1.5, -1.5) + turn * (Vec3::from(splat.position) * 2.0);
            assert!(close(written.position, expected.to_array()));
            assert!(close(written.scale, (Vec3::from(splat.scale) * 2.0).to_array()));
            let rotation = Quat::from_array(written.rotation);
            assert!(rotation.abs_diff_eq(turn * Quat::from_array(splat.rotation), 1e-5));
        }
    }

    #[test]
    fn nothing_is_written_until_the_placement_changes_or_the_export_is_invalidated() {
        let (mut export, mut out) = export();
        let placement = WorldPlacement::default();
        assert!(export.write(&placement, &mut out).unwrap());
        assert!(!export.write(&placement, &mut out).unwrap());
        let moved = WorldPlacement { position: [0.0, 0.0, -1.0], ..placement };
        assert!(export.write(&moved, &mut out).unwrap());
        assert!(!export.write(&moved, &mut out).unwrap());
        export.invalidate();
        assert!(export.write(&moved, &mut out).unwrap());
    }

    #[test]
    fn a_new_rig_pose_is_written() {
        let (scene, rig, _) = bound();
        let mut export = SplatExport::new(scene);
        let mut out = vec![WorldSplat::default(); export.splat_count()];
        assert!(export.write(&WorldPlacement::default(), &mut out).unwrap());
        let rest: Vec<_> = out.iter().map(|splat| splat.position).collect();
        assert!(!export.write(&WorldPlacement::default(), &mut out).unwrap());

        rig.commit_frame(Frame { expression: Some(&[0.5]), rotations: None, translation: None }).unwrap();
        assert!(export.write(&WorldPlacement::default(), &mut out).unwrap());
        assert!(out.iter().zip(&rest).any(|(posed, rest)| !close(posed.position, *rest)));
    }

    #[test]
    fn a_region_fade_is_written() {
        let (scene, _rig, ticket) = bound();
        let mut export = SplatExport::new(Arc::clone(&scene));
        let mut out = vec![WorldSplat::default(); export.splat_count()];
        export.write(&WorldPlacement::default(), &mut out).unwrap();
        let before: Vec<_> = out.iter().map(|splat| splat.opacity).collect();

        scene.set_region_opacity(ticket, Region::ALL[0], 0.5).unwrap();
        assert!(export.write(&WorldPlacement::default(), &mut out).unwrap());
        for (splat, before) in out.iter().zip(before) {
            assert!((splat.opacity - before * 0.5).abs() < 1e-6);
            assert!((splat.color[3] - splat.opacity).abs() < 1e-6);
            assert!((splat.color[0] - 0.5 * splat.opacity).abs() < 1e-6, "colour is premultiplied");
        }
    }

    #[test]
    fn splats_on_a_collapsed_triangle_are_hidden() {
        let (scene, rig, _) = bound();
        let mut export = SplatExport::new(scene);
        let mut out = vec![WorldSplat::default(); export.splat_count()];
        // The expression moves vertex 0 onto vertex 1.
        rig.commit_frame(Frame { expression: Some(&[1.0]), rotations: None, translation: None }).unwrap();
        export.write(&WorldPlacement::default(), &mut out).unwrap();
        assert!(
            out.iter()
                .all(|splat| splat.opacity.to_bits() == 0 && splat.color.iter().all(|c| c.to_bits() == 0))
        );
    }

    #[test]
    fn invalid_placements_and_short_outputs_write_nothing() {
        let (mut export, mut out) = export();
        let bad = [
            WorldPlacement { scale: 0.0, ..WorldPlacement::default() },
            WorldPlacement { scale: f32::NAN, ..WorldPlacement::default() },
            WorldPlacement { position: [f32::INFINITY, 0.0, 0.0], ..WorldPlacement::default() },
            WorldPlacement { rotation: [0.0, 0.0, 0.0, 2.0], ..WorldPlacement::default() },
        ];
        for placement in bad {
            assert_eq!(export.write(&placement, &mut out), Err(ExportError::Placement));
        }
        assert!(out.iter().all(|splat| *splat == WorldSplat::default()));

        let needed = export.splat_count();
        let mut short = vec![WorldSplat::default(); needed - 1];
        assert_eq!(
            export.write(&WorldPlacement::default(), &mut short),
            Err(ExportError::TooSmall { capacity: needed - 1, needed })
        );
    }

    #[test]
    fn the_solved_expression_is_copied() {
        let (scene, rig, _) = bound();
        let export = SplatExport::new(scene);
        let mut out = [9.0; 3];
        assert_eq!(export.expression(&mut out), Ok(1));
        assert_eq!(out[0].to_bits(), 0.0f32.to_bits());
        assert_eq!(out[1].to_bits(), 9.0f32.to_bits(), "values past the expression are untouched");
        rig.commit_frame(Frame { expression: Some(&[0.25]), rotations: None, translation: None }).unwrap();
        assert_eq!(export.expression(&mut out), Ok(1));
        assert!((out[0] - 0.25).abs() < 1e-6);
        assert_eq!(export.expression(&mut []), Err(ExportError::TooSmall { capacity: 0, needed: 1 }));
    }

    #[test]
    fn an_unbound_scene_has_no_expression() {
        let (export, _) = export();
        assert_eq!(export.expression(&mut [0.0; 4]), Err(ExportError::Unbound));
    }

    #[test]
    fn a_world_splat_is_64_bytes() {
        assert_eq!(size_of::<WorldSplat>(), 64);
        assert_eq!(size_of::<WorldPlacement>(), 32);
    }
}

use gaussian_core::{
    Bounds, GaussianCloud,
    glam::{Mat3, Quat, Vec3},
};

use crate::{GnmModel, Region};

/// Similarity transform that places a cloud on the model before binding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alignment {
    /// Uniform scale, applied first.
    pub scale: f32,
    /// Rotation, applied second.
    pub rotation: Quat,
    /// Translation, applied last.
    pub translation: Vec3,
}

impl Default for Alignment {
    fn default() -> Self {
        Self { scale: 1.0, rotation: Quat::IDENTITY, translation: Vec3::ZERO }
    }
}

/// Where a bound splat ends up after the surface moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Splat center.
    pub position: Vec3,
    /// Splat rotation.
    pub rotation: Quat,
    /// Factor to apply to the splat's original scale.
    pub scale: f32,
}

/// Why a cloud could not be bound.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum BindError {
    /// The alignment has a non-finite value, a zero rotation or a scale that is not positive.
    #[error("alignment must be finite with a positive scale and a non-zero rotation")]
    Alignment,
    /// The mesh has no triangle with an area.
    #[error("model has no usable triangles")]
    NoSurface,
}

#[derive(Clone, Copy, Debug)]
struct Anchor {
    triangle: u32,
    barycentric: [f32; 2],
    /// Offset from the surface point in the triangle's frame, in units of its size.
    offset: Vec3,
    rotation: Quat,
    scale: f32,
}

/// Attaches every splat of a cloud to its nearest triangle.
///
/// Each splat keeps its offset, rotation and size relative to a frame built on that triangle.
#[derive(Clone, Debug)]
pub struct SurfaceBinding {
    anchors: Vec<Anchor>,
    fade: Vec<f32>,
    regions: Vec<Region>,
    bounds: Bounds,
    max_distance: f32,
}

/// Orthonormal frame of a triangle and the square root of twice its area.
fn triangle_frame([a, b, c]: [Vec3; 3]) -> Option<(Quat, f32)> {
    let normal = (b - a).cross(c - a);
    let size = normal.length().sqrt();
    let x = (b - a).try_normalize()?;
    let z = normal.try_normalize()?;
    Some((Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z)), size))
}

fn corners(vertices: &[Vec3], triangle: [u32; 3]) -> [Vec3; 3] {
    triangle.map(|v| vertices[v as usize])
}

fn surface_point([a, b, c]: [Vec3; 3], [v, w]: [f32; 2]) -> Vec3 {
    a + (b - a) * v + (c - a) * w
}

impl SurfaceBinding {
    /// Binds `cloud` to `model` in the pose given by `vertices`, which is normally the rest pose.
    ///
    /// # Errors
    /// Returns an error when `alignment` is invalid or the mesh has no usable triangle.
    ///
    /// # Panics
    /// Panics if `vertices` does not belong to `model`.
    pub fn new(
        cloud: &GaussianCloud,
        model: &GnmModel,
        vertices: &[Vec3],
        alignment: Alignment,
    ) -> Result<Self, BindError> {
        assert_eq!(vertices.len(), model.vertex_count());
        let valid = alignment.scale > 0.0 && alignment.scale.is_finite() && alignment.translation.is_finite();
        let rotation =
            Quat::from_vec4(gaussian_core::glam::Vec4::from(alignment.rotation).normalize_or_zero());
        if !valid || !rotation.is_normalized() {
            return Err(BindError::Alignment);
        }

        let tree = TriangleTree::new(vertices, &model.triangles).ok_or(BindError::NoSurface)?;
        let mut binding = Self {
            anchors: Vec::with_capacity(cloud.len()),
            fade: Vec::with_capacity(cloud.len()),
            regions: Vec::with_capacity(cloud.len()),
            bounds: Bounds { min: Vec3::INFINITY, max: Vec3::NEG_INFINITY },
            max_distance: 0.0,
        };
        for splat in cloud.splats() {
            let position = rotation * (Vec3::from(splat.position) * alignment.scale) + alignment.translation;
            binding.bounds.min = binding.bounds.min.min(position);
            binding.bounds.max = binding.bounds.max.max(position);
            let nearest = tree.nearest(position);
            let [a, b, c] = model.triangles[nearest.triangle as usize].map(|v| v as usize);
            let triangle = [a, b, c].map(|v| vertices[v]);
            let (frame, size) = triangle_frame(triangle).expect("the tree has no flat triangles");
            let [v, w] = nearest.barycentric;
            binding.anchors.push(Anchor {
                triangle: nearest.triangle,
                barycentric: nearest.barycentric,
                offset: frame.inverse() * (position - surface_point(triangle, nearest.barycentric)) / size,
                rotation: frame.inverse() * rotation * Quat::from_array(splat.rotation),
                scale: alignment.scale / size,
            });
            binding.fade.push(model.fade[a] * (1.0 - v - w) + model.fade[b] * v + model.fade[c] * w);
            binding.regions.push(model.regions[a]);
            binding.max_distance = binding.max_distance.max(nearest.distance_squared.sqrt());
        }
        Ok(binding)
    }

    /// Binds anatomical surfaces by triangle ID, falling back to nearest for unlabelled splats.
    ///
    /// Entries are in decoded splat order. Verify asset digests and topology before calling.
    /// This only changes rest-pose binding. Placement and animation use the ordinary anchors.
    ///
    /// # Errors
    /// Returns an error for mismatched lengths, invalid alignment, missing or collapsed faces.
    pub fn with_surface_map(
        cloud: &GaussianCloud,
        model: &GnmModel,
        vertices: &[Vec3],
        alignment: Alignment,
        faces: &[Option<u32>],
    ) -> Result<Self, BindError> {
        if vertices.len() != model.vertex_count() || faces.len() != cloud.len() {
            return Err(BindError::NoSurface);
        }
        let mut binding = Self::new(cloud, model, vertices, alignment)?;
        let rotation =
            Quat::from_vec4(gaussian_core::glam::Vec4::from(alignment.rotation).normalize_or_zero());
        binding.max_distance = 0.0;
        for (i, (face, splat)) in faces.iter().zip(cloud.splats()).enumerate() {
            let position = rotation * (Vec3::from(splat.position) * alignment.scale) + alignment.translation;
            let id = face.unwrap_or(binding.anchors[i].triangle);
            let indices = *model.triangles.get(id as usize).ok_or(BindError::NoSurface)?;
            let triangle = corners(vertices, indices);
            let barycentric = closest_barycentric(triangle, position);
            let delta = position - surface_point(triangle, barycentric);
            binding.max_distance = binding.max_distance.max(delta.length());
            if face.is_some() {
                let (frame, size) = triangle_frame(triangle).ok_or(BindError::NoSurface)?;
                binding.anchors[i] = Anchor {
                    triangle: id,
                    barycentric,
                    offset: frame.inverse() * delta / size,
                    rotation: frame.inverse() * rotation * Quat::from_array(splat.rotation),
                    scale: alignment.scale / size,
                };
                let [v, w] = barycentric;
                let [a, b, c] = indices.map(|j| j as usize);
                binding.fade[i] = model.fade[a] * (1.0 - v - w) + model.fade[b] * v + model.fade[c] * w;
                binding.regions[i] = model.regions[a];
            }
        }
        Ok(binding)
    }

    /// Opacity factor of each splat, from the model's cropped edges.
    #[must_use]
    pub fn fade(&self) -> &[f32] {
        &self.fade
    }

    /// Region of each splat.
    #[must_use]
    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    /// Bounds of the splat centers after alignment, in the pose that the cloud was bound in.
    #[must_use]
    pub fn bounds(&self) -> Bounds {
        self.bounds
    }

    /// Largest distance between a splat and the surface it is bound to, in metres.
    #[must_use]
    pub fn max_distance(&self) -> f32 {
        self.max_distance
    }

    /// Places every splat on the deformed mesh, in cloud order.
    ///
    /// A triangle that has collapsed gives `None`.
    pub fn placements<'a>(
        &'a self,
        model: &'a GnmModel,
        vertices: &'a [Vec3],
    ) -> impl ExactSizeIterator<Item = Option<Placement>> + 'a {
        self.anchors.iter().map(|anchor| {
            let triangle = corners(vertices, model.triangles[anchor.triangle as usize]);
            let (frame, size) = triangle_frame(triangle)?;
            Some(Placement {
                position: surface_point(triangle, anchor.barycentric) + frame * (anchor.offset * size),
                rotation: frame * anchor.rotation,
                scale: anchor.scale * size,
            })
        })
    }
}

#[derive(Clone, Copy)]
struct Nearest {
    triangle: u32,
    barycentric: [f32; 2],
    distance_squared: f32,
}

struct Node {
    min: Vec3,
    max: Vec3,
    /// A leaf holds `start..end` of `order`. An inner node's children are `start` and `end`.
    start: u32,
    end: u32,
    leaf: bool,
}

/// Bounding-volume hierarchy for nearest-triangle queries.
struct TriangleTree {
    nodes: Vec<Node>,
    order: Vec<u32>,
    triangles: Vec<[Vec3; 3]>,
}

const LEAF_SIZE: usize = 4;

impl TriangleTree {
    fn new(vertices: &[Vec3], triangles: &[[u32; 3]]) -> Option<Self> {
        let triangles: Vec<_> = triangles.iter().map(|t| corners(vertices, *t)).collect();
        let mut order: Vec<u32> = (0..triangles.len() as u32)
            .filter(|t| triangle_frame(triangles[*t as usize]).is_some())
            .collect();
        if order.is_empty() {
            return None;
        }
        let mut tree = Self { nodes: Vec::new(), order: Vec::new(), triangles };
        tree.build(&mut order, 0);
        tree.order = order;
        Some(tree)
    }

    fn build(&mut self, order: &mut [u32], offset: usize) -> u32 {
        let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for corner in order.iter().flat_map(|t| self.triangles[*t as usize]) {
            min = min.min(corner);
            max = max.max(corner);
        }
        let index = self.nodes.len() as u32;
        self.nodes.push(Node {
            min,
            max,
            start: offset as u32,
            end: (offset + order.len()) as u32,
            leaf: true,
        });
        if order.len() > LEAF_SIZE {
            let axis = (max - min).max_position();
            let middle = order.len() / 2;
            let key = |t: &u32| self.triangles[*t as usize].iter().map(|corner| corner[axis]).sum::<f32>();
            order.select_nth_unstable_by(middle, |a, b| key(a).total_cmp(&key(b)));
            let (left, right) = order.split_at_mut(middle);
            let start = self.build(left, offset);
            let end = self.build(right, offset + middle);
            let node = &mut self.nodes[index as usize];
            (node.start, node.end, node.leaf) = (start, end, false);
        }
        index
    }

    fn nearest(&self, point: Vec3) -> Nearest {
        let mut best = Nearest { triangle: 0, barycentric: [0.0; 2], distance_squared: f32::INFINITY };
        self.search(0, point, &mut best);
        best
    }

    fn search(&self, index: u32, point: Vec3, best: &mut Nearest) {
        let node = &self.nodes[index as usize];
        if node.leaf {
            for triangle in &self.order[node.start as usize..node.end as usize] {
                let corners = self.triangles[*triangle as usize];
                let barycentric = closest_barycentric(corners, point);
                let distance_squared = surface_point(corners, barycentric).distance_squared(point);
                if distance_squared < best.distance_squared {
                    *best = Nearest { triangle: *triangle, barycentric, distance_squared };
                }
            }
            return;
        }
        let distance = |child: u32| {
            let node = &self.nodes[child as usize];
            point.clamp(node.min, node.max).distance_squared(point)
        };
        let mut children = [(distance(node.start), node.start), (distance(node.end), node.end)];
        if children[1].0 < children[0].0 {
            children.swap(0, 1);
        }
        for (distance, child) in children {
            if distance < best.distance_squared {
                self.search(child, point, best);
            }
        }
    }
}

/// Closest point on a triangle, after Ericson, "Real-Time Collision Detection", 5.1.5.
fn closest_barycentric([a, b, c]: [Vec3; 3], point: Vec3) -> [f32; 2] {
    let (ab, ac) = (b - a, c - a);
    let ap = point - a;
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [0.0, 0.0];
    }
    let bp = point - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return [1.0, 0.0];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return [d1 / (d1 - d3), 0.0];
    }
    let cp = point - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 1.0];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return [0.0, d2 / (d2 - d6)];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return [1.0 - w, w];
    }
    let scale = 1.0 / (va + vb + vc);
    [vb * scale, vc * scale]
}

#[cfg(test)]
mod tests {
    use gaussian_core::GaussianSplat;

    use super::*;
    use crate::model::SkinJoint;

    /// A bent strip of three triangles. The last one has no area.
    fn model() -> GnmModel {
        let template = vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::new(1.0, 1.0, 0.4), Vec3::new(2.0, 0.0, 0.0)];
        let vertices = template.len();
        GnmModel {
            template,
            regions: vec![Region::Bust; vertices],
            fade: vec![1.0, 1.0, 0.0, 1.0, 1.0],
            triangles: vec![[0, 1, 2], [2, 1, 3], [0, 1, 4]],
            identity: Vec::new(),
            expression: Vec::new(),
            joint_names: vec!["root".into()],
            joint_parents: vec![0],
            joint_template: vec![Vec3::ZERO],
            joint_identity: Vec::new(),
            joint_orientations: vec![Mat3::IDENTITY],
            skin_joints: vec![SkinJoint { control: 0, twist_driver: None, twist_fraction: 0.0 }],
            influences: 1,
            skin_indices: vec![0; vertices],
            skin_weights: vec![1.0; vertices],
        }
        .validated()
        .unwrap()
    }

    fn cloud() -> GaussianCloud {
        let mut cloud = GaussianCloud::default();
        for i in 0..40_u8 {
            let t = f32::from(i) / 40.0;
            let splat = GaussianSplat {
                position: [t * 1.4 - 0.2, (t * 9.0).sin(), (t * 5.0).cos() * 0.3],
                scale: [0.01, 0.02, 0.03],
                rotation: Quat::from_rotation_y(t * 3.0).to_array(),
                opacity: 1.0,
                color_dc: [0.0; 3],
            };
            cloud.push(splat, &[]).unwrap();
        }
        cloud
    }

    fn assert_placed(actual: Placement, position: Vec3, rotation: Quat, scale: f32) {
        assert!(actual.position.abs_diff_eq(position, 1e-5), "{actual:?} {position}");
        assert!(actual.rotation.dot(rotation).abs() > 1.0 - 1e-5, "{actual:?} {rotation}");
        assert!((actual.scale - scale).abs() < 1e-5, "{actual:?} {scale}");
    }

    #[test]
    fn splats_follow_the_surface_exactly_under_a_similarity() {
        let (model, cloud) = (model(), cloud());
        let binding = SurfaceBinding::new(&cloud, &model, &model.template, Alignment::default()).unwrap();
        let turn = Quat::from_euler(gaussian_core::glam::EulerRot::XYZ, 0.4, -1.1, 2.0);
        for (turn, scale, shift) in
            [(Quat::IDENTITY, 1.0, Vec3::ZERO), (turn, 1.7, Vec3::new(3.0, -1.0, 0.5))]
        {
            let moved: Vec<Vec3> = model.template.iter().map(|v| turn * *v * scale + shift).collect();
            for (splat, placement) in cloud.splats().iter().zip(binding.placements(&model, &moved)) {
                let position = turn * Vec3::from(splat.position) * scale + shift;
                assert_placed(placement.unwrap(), position, turn * Quat::from_array(splat.rotation), scale);
            }
        }
    }

    #[test]
    fn touching_parts_follow_only_their_assigned_triangles() {
        let (model, cloud) = (model(), cloud());
        let mut rest = model.template.clone();
        rest[3] = rest[0];
        let bind = |ids: &[Option<u32>]| {
            SurfaceBinding::with_surface_map(&cloud, &model, &rest, Alignment::default(), ids)
        };
        assert!(bind(&[]).is_err());
        assert!(bind(&[Some(99); 40]).is_err());
        assert!(bind(&[Some(2); 40]).is_err());
        let first = bind(&[Some(0); 40]).unwrap();
        let second = bind(&[Some(1); 40]).unwrap();
        let automatic = bind(&[None; 40]).unwrap();
        let old = SurfaceBinding::new(&cloud, &model, &rest, Alignment::default()).unwrap();
        let mut moved = rest.clone();
        moved[3].z += 0.5;
        let positions = |binding: &SurfaceBinding, pose: &[Vec3]| {
            binding.placements(&model, pose).map(|p| p.unwrap().position).collect::<Vec<_>>()
        };
        assert_eq!(positions(&automatic, &moved), positions(&old, &moved));
        assert_eq!(positions(&first, &rest), positions(&first, &moved));
        assert_ne!(positions(&second, &rest), positions(&second, &moved));
    }

    #[test]
    fn alignment_is_applied_before_binding() {
        let (model, cloud) = (model(), cloud());
        let alignment = Alignment {
            scale: 0.5,
            rotation: Quat::from_rotation_z(1.0),
            translation: Vec3::new(0.1, 0.2, 0.3),
        };
        let binding = SurfaceBinding::new(&cloud, &model, &model.template, alignment).unwrap();
        let Bounds { min, max } = binding.bounds();
        for (splat, placement) in cloud.splats().iter().zip(binding.placements(&model, &model.template)) {
            let position =
                alignment.rotation * Vec3::from(splat.position) * alignment.scale + alignment.translation;
            let rotation = alignment.rotation * Quat::from_array(splat.rotation);
            assert_placed(placement.unwrap(), position, rotation, alignment.scale);
            assert_eq!(position.clamp(min, max), position);
        }
        let broken = Alignment { scale: 0.0, ..alignment };
        assert!(matches!(
            SurfaceBinding::new(&cloud, &model, &model.template, broken),
            Err(BindError::Alignment)
        ));
    }

    #[test]
    fn collapsed_triangles_are_reported() {
        let (model, cloud) = (model(), cloud());
        let binding = SurfaceBinding::new(&cloud, &model, &model.template, Alignment::default()).unwrap();
        let flat = vec![Vec3::ZERO; model.vertex_count()];
        assert!(binding.placements(&model, &flat).all(|placement| placement.is_none()));
    }

    #[test]
    fn the_tree_agrees_with_an_exhaustive_search() {
        let model = model();
        let tree = TriangleTree::new(&model.template, &model.triangles).unwrap();
        for splat in cloud().splats() {
            let point = Vec3::from(splat.position);
            let expected = model.triangles[..2]
                .iter()
                .map(|t| {
                    let corners = corners(&model.template, *t);
                    surface_point(corners, closest_barycentric(corners, point)).distance_squared(point)
                })
                .fold(f32::INFINITY, f32::min);
            assert!((tree.nearest(point).distance_squared - expected).abs() < 1e-6);
        }
    }

    #[test]
    fn packs_reject_truncation_and_bad_indices() {
        let model = model();
        let pack = model.to_pack();
        assert_eq!(GnmModel::from_pack(&pack).unwrap(), model);
        for length in 0..pack.len() {
            assert!(GnmModel::from_pack(&pack[..length]).is_err(), "{length} bytes");
        }
        let mut broken = model;
        broken.triangles[0][0] = 99;
        assert!(GnmModel::from_pack(&broken.to_pack()).is_err());
    }
}

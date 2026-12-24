use crate::{GnmModel, Region, model::Component};

/// Joints whose skin forms the bust. The arms are left out, so the shoulders fade.
const BUST: [&str; 7] =
    ["spine_3", "neck", "head", "left_eye", "right_eye", "left_shoulder", "right_shoulder"];

/// Weight below which a vertex is invisible and can be dropped.
const MIN_FADE: f32 = 1.0 / 255.0;

impl GnmModel {
    /// Keeps the bust and hands, the parts that a spatial persona shows.
    ///
    /// Joints and coefficients keep their count and order, so parameters for the full body
    /// still apply. The new edges fade out along the original skinning weights.
    #[must_use]
    pub fn cropped_to_persona(&self) -> Self {
        let region_of_joint: Vec<Option<Region>> = self
            .skin_joints
            .iter()
            .map(|skin| match self.joint_names[skin.control as usize].as_str() {
                name if BUST.contains(&name) => Some(Region::Bust),
                name if name.starts_with("left_hand") => Some(Region::LeftHand),
                name if name.starts_with("right_hand") => Some(Region::RightHand),
                _ => None,
            })
            .collect();

        let mut regions = Vec::new();
        let mut fade = Vec::new();
        let mut kept = Vec::new();
        for vertex in 0..self.vertex_count() {
            let mut totals = [0.0_f32; Region::ALL.len()];
            for slot in vertex * self.influences..(vertex + 1) * self.influences {
                if let Some(region) = region_of_joint[usize::from(self.skin_indices[slot])] {
                    totals[region as usize] += self.skin_weights[slot];
                }
            }
            let (region, total) = Region::ALL
                .into_iter()
                .zip(totals)
                .fold((Region::Bust, 0.0), |best, next| if next.1 > best.1 { next } else { best });
            if total >= MIN_FADE {
                kept.push(vertex);
                regions.push(region);
                fade.push(total.min(1.0));
            }
        }

        let mut new_index = vec![None; self.vertex_count()];
        for (new, old) in kept.iter().enumerate() {
            new_index[*old] = Some(new as u32);
        }
        let remap = |vertex: u32| new_index[vertex as usize];
        let crop = |components: &[Component]| -> Vec<Component> {
            components
                .iter()
                .map(|component| {
                    let (vertices, offsets) = component
                        .vertices
                        .iter()
                        .zip(&component.offsets)
                        .filter_map(|(vertex, offset)| Some((remap(u32::from(*vertex))? as u16, *offset)))
                        .unzip();
                    Component { vertices, offsets, step: component.step }
                })
                .collect()
        };
        let slots = || kept.iter().flat_map(|v| v * self.influences..(v + 1) * self.influences);

        Self {
            template: kept.iter().map(|v| self.template[*v]).collect(),
            triangles: self
                .triangles
                .iter()
                .filter_map(|[a, b, c]| Some([remap(*a)?, remap(*b)?, remap(*c)?]))
                .collect(),
            identity: crop(&self.identity),
            expression: crop(&self.expression),
            skin_indices: slots().map(|slot| self.skin_indices[slot]).collect(),
            skin_weights: slots().map(|slot| self.skin_weights[slot]).collect(),
            regions,
            fade,
            joint_names: self.joint_names.clone(),
            joint_parents: self.joint_parents.clone(),
            joint_template: self.joint_template.clone(),
            joint_identity: self.joint_identity.clone(),
            joint_orientations: self.joint_orientations.clone(),
            skin_joints: self.skin_joints.clone(),
            influences: self.influences,
        }
    }
}

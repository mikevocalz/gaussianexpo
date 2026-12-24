use glam::Mat4;

const BUCKETS: usize = 1 << 16;

/// Back-to-front counting sort over quantized view depth.
///
/// Buffers are reused between frames, so sorting a cloud of stable size does not allocate.
#[derive(Debug, Default)]
pub struct DepthSorter {
    keys: Vec<u16>,
    depths: Vec<f32>,
    counts: Vec<u32>,
    order: Vec<u32>,
}

impl DepthSorter {
    /// Sorts `positions` from farthest to nearest and returns their indices.
    ///
    /// Splats behind the camera are left out.
    pub fn sort(&mut self, view: &Mat4, positions: impl Iterator<Item = [f32; 3]>) -> &[u32] {
        let row = view.row(2);
        self.depths.clear();
        self.depths.extend(positions.map(|p| -(row.x * p[0] + row.y * p[1] + row.z * p[2] + row.w)));

        let (mut near, mut far) = (f32::INFINITY, 0.0_f32);
        for depth in self.depths.iter().copied().filter(|d| *d > 0.0) {
            near = near.min(depth);
            far = far.max(depth);
        }
        self.order.clear();
        if near > far {
            return &self.order;
        }

        let to_bucket = (BUCKETS - 1) as f32 / (far - near).max(f32::MIN_POSITIVE);
        self.counts.clear();
        self.counts.resize(BUCKETS, 0);
        self.keys.clear();
        for depth in &self.depths {
            let key = ((far - depth) * to_bucket).clamp(0.0, (BUCKETS - 1) as f32) as u16;
            self.keys.push(key);
            self.counts[usize::from(key)] += u32::from(*depth > 0.0);
        }
        let mut offset = 0;
        for count in &mut self.counts {
            offset += std::mem::replace(count, offset);
        }
        self.order.resize(offset as usize, 0);
        for (index, (key, depth)) in self.keys.iter().zip(&self.depths).enumerate() {
            if *depth > 0.0 {
                let slot = &mut self.counts[usize::from(*key)];
                self.order[*slot as usize] = index as u32;
                *slot += 1;
            }
        }
        &self.order
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_back_to_front_and_drops_splats_behind_the_camera() {
        let positions = [[0.0, 0.0, -1.0], [0.0, 0.0, -5.0], [0.0, 0.0, 2.0], [0.0, 0.0, -3.0]];
        let mut sorter = DepthSorter::default();
        assert_eq!(sorter.sort(&Mat4::IDENTITY, positions.into_iter()), [1, 3, 0]);
        assert!(sorter.sort(&Mat4::IDENTITY, [[0.0, 0.0, 1.0]].into_iter()).is_empty());
        assert_eq!(sorter.sort(&Mat4::IDENTITY, [[0.0, 0.0, -1.0]; 3].into_iter()), [0, 1, 2]);
    }
}

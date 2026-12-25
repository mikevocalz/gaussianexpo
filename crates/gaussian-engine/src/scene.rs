use std::sync::{
    Arc, Mutex, MutexGuard, PoisonError,
    atomic::{AtomicU64, Ordering},
};

use gaussian_core::{Bounds, GaussianCloud, SourceAxes};
use gaussian_gnm::{Alignment, BindError, Region, SurfaceBinding};
use gaussian_io::{DecodeError, Decoded, Format};
use gaussian_render::{RenderError, SplatRenderer};

use crate::Rig;

/// A splat cloud, optionally attached to a rig.
#[derive(Debug)]
pub struct Scene {
    serial: u64,
    cloud: GaussianCloud,
    skipped: usize,
    bounds: Bounds,
    state: Mutex<SceneState>,
}

#[derive(Debug)]
struct SceneState {
    attachment: Option<Arc<Attachment>>,
    region_opacity: [f32; Region::ALL.len()],
    version: u64,
}

#[derive(Debug)]
struct Attachment {
    rig: Arc<Rig>,
    binding: SurfaceBinding,
}

impl Scene {
    /// Decodes a splat file.
    ///
    /// # Errors
    /// Returns an error when the file cannot be decoded.
    pub fn decode(bytes: &[u8], format: Option<Format>, axes: SourceAxes) -> Result<Self, DecodeError> {
        let Decoded { cloud, skipped } = gaussian_io::decode(bytes, format, axes)?;
        Self::new(cloud, skipped).ok_or(DecodeError::Empty)
    }

    /// Wraps a cloud. Returns `None` if it is empty.
    #[must_use]
    pub fn new(cloud: GaussianCloud, skipped: usize) -> Option<Self> {
        static SERIAL: AtomicU64 = AtomicU64::new(1);
        let bounds = cloud.bounds()?;
        Some(Self {
            serial: SERIAL.fetch_add(1, Ordering::Relaxed),
            cloud,
            skipped,
            bounds,
            state: Mutex::new(SceneState {
                attachment: None,
                region_opacity: [1.0; Region::ALL.len()],
                version: 0,
            }),
        })
    }

    /// The cloud as it was decoded.
    #[must_use]
    pub fn cloud(&self) -> &GaussianCloud {
        &self.cloud
    }

    /// Splats that the decoder left out as invalid.
    #[must_use]
    pub fn skipped(&self) -> usize {
        self.skipped
    }

    /// Bounds of the cloud as it was decoded.
    #[must_use]
    pub fn bounds(&self) -> Bounds {
        self.bounds
    }

    /// Bounds of the cloud where it is drawn: aligned to its rig in the rest pose, if it has one.
    #[must_use]
    pub fn placed_bounds(&self) -> Bounds {
        self.state().attachment.as_ref().map_or(self.bounds, |attachment| attachment.binding.bounds())
    }

    fn state(&self) -> MutexGuard<'_, SceneState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Attaches the cloud to `rig`, matching it to the identity that the rig has while this runs,
    /// in the rest pose.
    ///
    /// Returns the largest distance from a splat to the surface, in metres. A large value
    /// means that the alignment is wrong.
    ///
    /// # Errors
    /// Returns an error when the alignment is invalid.
    pub fn bind(&self, rig: Arc<Rig>, alignment: Alignment) -> Result<f32, BindError> {
        let rest = rig.evaluated().state.rest_vertices().to_vec();
        let binding = SurfaceBinding::new(&self.cloud, rig.model(), &rest, alignment)?;
        let distance = binding.max_distance();
        let mut state = self.state();
        state.attachment = Some(Arc::new(Attachment { rig, binding }));
        state.version += 1;
        Ok(distance)
    }

    /// Fades one region of a bound cloud, for example while a hand is not tracked.
    pub fn set_region_opacity(&self, region: Region, opacity: f32) {
        let mut state = self.state();
        let slot = &mut state.region_opacity[region as usize];
        let opacity = if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { 0.0 };
        if slot.to_bits() != opacity.to_bits() {
            *slot = opacity;
            state.version += 1;
        }
    }
}

/// Tracks what a renderer has already uploaded, so that still scenes cost nothing.
#[derive(Debug, Default)]
pub struct SceneSync {
    uploaded: Option<Uploaded>,
}

#[derive(Debug, PartialEq)]
struct Uploaded {
    scene: u64,
    version: u64,
    pose: u64,
}

impl SceneSync {
    /// Brings `renderer` up to date with `scene`. Returns whether anything changed.
    ///
    /// # Errors
    /// Returns an error when the cloud does not fit the GPU.
    pub fn sync(&mut self, renderer: &mut SplatRenderer, scene: Option<&Scene>) -> Result<bool, RenderError> {
        let Some(scene) = scene else {
            let had_scene = self.uploaded.take().is_some();
            if had_scene {
                renderer.set_cloud(&GaussianCloud::default())?;
            }
            return Ok(had_scene);
        };

        let (attachment, region_opacity, version) = {
            let state = scene.state();
            (state.attachment.clone(), state.region_opacity, state.version)
        };
        let pose = attachment.as_ref().map(|attachment| attachment.rig.evaluated());
        let next =
            Uploaded { scene: scene.serial, version, pose: pose.as_ref().map_or(0, |pose| pose.version) };
        if self.uploaded.as_ref() == Some(&next) {
            return Ok(false);
        }
        if self.uploaded.as_ref().is_none_or(|uploaded| uploaded.scene != scene.serial) {
            // Stays `None` if the upload fails, so the next frame tries again.
            self.uploaded = None;
            renderer.set_cloud(&scene.cloud)?;
        }
        if let (Some(attachment), Some(pose)) = (&attachment, &pose) {
            let binding = &attachment.binding;
            let placements = binding.placements(attachment.rig.model(), pose.state.vertices());
            renderer.update_instances(|instances| {
                let attributes = binding.fade().iter().zip(binding.regions());
                let splats = scene.cloud.splats().iter().zip(placements).zip(attributes);
                for (instance, ((splat, placement), (fade, region))) in instances.iter_mut().zip(splats) {
                    let Some(placement) = placement else {
                        instance.opacity = 0.0;
                        continue;
                    };
                    instance.position = placement.position.to_array();
                    instance.rotation = placement.rotation.to_array();
                    instance.scale = splat.scale.map(|scale| scale * placement.scale);
                    instance.opacity = splat.opacity * fade * region_opacity[*region as usize];
                }
            });
        }
        self.uploaded = Some(next);
        Ok(true)
    }
}

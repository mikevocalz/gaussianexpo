use std::sync::{
    Arc, Mutex, MutexGuard, PoisonError,
    atomic::{AtomicU64, Ordering},
};

use gaussian_core::{
    Bounds, GaussianCloud, SourceAxes,
    glam::{Quat, Vec3},
};
use gaussian_gnm::{Alignment, BindError, Region, SurfaceBinding};
use gaussian_io::{DecodeError, Decoded, Format};
use gaussian_render::{RenderError, SplatRenderer};

use crate::{Rig, rig::Pose};

/// A splat cloud, optionally attached to a rig.
#[derive(Debug)]
pub struct Scene {
    serial: u64,
    cloud: GaussianCloud,
    skipped: usize,
    bounds: Bounds,
    /// Latest bind ticket handed out. Only that bind may install its attachment.
    requested: AtomicU64,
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
    ticket: u64,
    identity_version: u64,
    regions: [bool; Region::ALL.len()],
}

impl Attachment {
    fn is_stale(&self, ticket: u64) -> bool {
        self.ticket != ticket || self.rig.identity_version() != self.identity_version
    }
}

/// A bind that has started. Made by [`Scene::request`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct BindRequest {
    ticket: u64,
    identity_version: u64,
}

/// The result of [`Scene::bind`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bound {
    /// Identifies this bind. It is stale once a newer bind is requested or the rig's identity changes.
    pub ticket: u64,
    /// Largest distance from a splat to the surface, in metres.
    pub max_distance: f32,
    /// Which of [`Region::ALL`] the rig has.
    pub regions: [bool; Region::ALL.len()],
}

/// Why [`Scene::set_region_opacity`] refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum RegionError {
    /// The ticket is not the scene's current, fresh binding.
    #[error("the binding is stale: bind the scene again")]
    Stale,
    /// The bound rig has no vertices in this region.
    #[error("the rig has no such region")]
    Unavailable,
}

/// One splat where it is drawn, in engine space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PosedSplat {
    /// Center.
    pub position: Vec3,
    /// Unit rotation.
    pub rotation: Quat,
    /// Standard deviation along each local axis.
    pub scale: Vec3,
    /// Opacity in `[0, 1]`. Zero for a splat on a collapsed triangle.
    pub opacity: f32,
}

/// Identifies what [`Scene::pose`] saw: the scene, its binding and fades, and its rig's pose.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stamp {
    scene: u64,
    version: u64,
    pose: u64,
}

/// A scene's splats as they stand during one [`Scene::pose`] call.
pub struct Posed<'a> {
    cloud: &'a GaussianCloud,
    bound: Option<(&'a Attachment, &'a Pose, [f32; Region::ALL.len()])>,
}

impl Posed<'_> {
    /// Whether the scene is attached to a rig.
    #[must_use]
    pub fn is_bound(&self) -> bool {
        self.bound.is_some()
    }

    /// The bound rig's expression coefficients after its driver solved, or `None` if unbound.
    #[must_use]
    pub fn expression(&self) -> Option<&[f32]> {
        self.bound.map(|(_, pose, _)| pose.state.expression())
    }

    /// Every splat in cloud order: on the posed rig if bound, else as decoded.
    pub fn splats(&self) -> Box<dyn ExactSizeIterator<Item = PosedSplat> + '_> {
        let decoded = |splat: &gaussian_core::GaussianSplat| PosedSplat {
            position: Vec3::from(splat.position),
            rotation: Quat::from_array(splat.rotation),
            scale: Vec3::from(splat.scale),
            opacity: splat.opacity,
        };
        let Some((attachment, pose, region_opacity)) = self.bound else {
            return Box::new(self.cloud.splats().iter().map(decoded));
        };
        let binding = &attachment.binding;
        let placements = binding.placements(attachment.rig.model(), pose.state.vertices());
        let attributes = binding.fade().iter().zip(binding.regions());
        Box::new(self.cloud.splats().iter().zip(placements).zip(attributes).map(
            move |((splat, placement), (fade, region))| match placement {
                Some(placement) => PosedSplat {
                    position: placement.position,
                    rotation: placement.rotation,
                    scale: Vec3::from(splat.scale) * placement.scale,
                    opacity: splat.opacity * fade * region_opacity[*region as usize],
                },
                None => PosedSplat { opacity: 0.0, ..decoded(splat) },
            },
        ))
    }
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
            requested: AtomicU64::new(0),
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

    /// Calls `visit` with the splats as they stand now, solving the rig's driver if it has one.
    ///
    /// The rig's pose stays locked until `visit` returns.
    pub fn pose<R>(&self, visit: impl FnOnce(Stamp, &Posed<'_>) -> R) -> R {
        let (attachment, region_opacity, version) = {
            let state = self.state();
            (state.attachment.clone(), state.region_opacity, state.version)
        };
        let pose = attachment.as_ref().map(|attachment| attachment.rig.evaluated());
        let stamp = Stamp { scene: self.serial, version, pose: pose.as_ref().map_or(0, |pose| pose.version) };
        let bound = attachment.as_deref().zip(pose.as_deref()).map(|(a, p)| (a, p, region_opacity));
        visit(stamp, &Posed { cloud: &self.cloud, bound })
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
    /// When binds overlap, the last one requested is attached, whichever finishes first. The others
    /// return stale tickets.
    ///
    /// # Errors
    /// Returns an error when the alignment is invalid.
    pub fn bind(&self, rig: Arc<Rig>, alignment: Alignment) -> Result<Bound, BindError> {
        let request = self.request(&rig);
        let binding = self.surface(&rig, alignment)?;
        Ok(self.install(request, rig, binding))
    }

    /// Takes the next ticket and notes the rig's identity before its rest pose is read.
    #[cfg(test)]
    pub(crate) fn is_attached_to(&self, rig: &Arc<Rig>) -> bool {
        self.state().attachment.as_ref().is_some_and(|attachment| Arc::ptr_eq(&attachment.rig, rig))
    }

    pub(crate) fn request(&self, rig: &Rig) -> BindRequest {
        let identity_version = rig.identity_version();
        BindRequest { ticket: self.requested.fetch_add(1, Ordering::AcqRel) + 1, identity_version }
    }

    pub(crate) fn surface(&self, rig: &Rig, alignment: Alignment) -> Result<SurfaceBinding, BindError> {
        let rest = rig.evaluated().state.rest_vertices().to_vec();
        SurfaceBinding::new(&self.cloud, rig.model(), &rest, alignment)
    }

    /// Attaches `binding` unless a newer bind was requested since `request`.
    pub(crate) fn install(&self, request: BindRequest, rig: Arc<Rig>, binding: SurfaceBinding) -> Bound {
        let mut regions = [false; Region::ALL.len()];
        for &region in rig.model().regions() {
            regions[region as usize] = true;
        }
        let bound = Bound { ticket: request.ticket, max_distance: binding.max_distance(), regions };
        let mut state = self.state();
        if self.requested.load(Ordering::Acquire) == request.ticket {
            state.attachment = Some(Arc::new(Attachment {
                rig,
                binding,
                ticket: request.ticket,
                identity_version: request.identity_version,
                regions,
            }));
            state.version += 1;
        }
        bound
    }

    /// Whether `ticket` is no longer the scene's attached binding, or its rig's identity changed.
    #[must_use]
    pub fn is_stale(&self, ticket: u64) -> bool {
        self.state().attachment.as_ref().is_none_or(|attachment| attachment.is_stale(ticket))
    }

    /// Fades one region of a bound cloud, for example while a hand is not tracked.
    ///
    /// # Errors
    /// Returns an error if `ticket` is stale or the rig has no such region.
    pub fn set_region_opacity(&self, ticket: u64, region: Region, opacity: f32) -> Result<(), RegionError> {
        let mut state = self.state();
        let attachment =
            state.attachment.as_ref().filter(|a| !a.is_stale(ticket)).ok_or(RegionError::Stale)?;
        if !attachment.regions[region as usize] {
            return Err(RegionError::Unavailable);
        }
        let slot = &mut state.region_opacity[region as usize];
        let opacity = if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { 0.0 };
        if slot.to_bits() != opacity.to_bits() {
            *slot = opacity;
            state.version += 1;
        }
        Ok(())
    }
}

/// Tracks what a renderer has already uploaded, so that still scenes cost nothing.
#[derive(Debug, Default)]
pub struct SceneSync {
    uploaded: Option<Stamp>,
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
        scene.pose(|stamp, posed| {
            if self.uploaded == Some(stamp) {
                return Ok(false);
            }
            if self.uploaded.is_none_or(|uploaded| uploaded.scene != stamp.scene) {
                // Validation failures keep the previous cloud and its upload record intact.
                renderer.set_cloud(&scene.cloud)?;
            }
            if posed.is_bound() {
                renderer.update_instances(|instances| {
                    for (instance, splat) in instances.iter_mut().zip(posed.splats()) {
                        instance.position = splat.position.to_array();
                        instance.rotation = splat.rotation.to_array();
                        instance.scale = splat.scale.to_array();
                        instance.opacity = splat.opacity;
                    }
                });
            }
            self.uploaded = Some(stamp);
            Ok(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{cloud, pack};

    fn scene() -> Scene {
        Scene::new(cloud(), 0).unwrap()
    }

    fn rig(regions: [u8; 3]) -> Arc<Rig> {
        Arc::new(Rig::from_pack(&pack(regions)).unwrap())
    }

    fn finish(scene: &Scene, request: BindRequest, rig: &Arc<Rig>) -> Bound {
        let binding = scene.surface(rig, Alignment::default()).unwrap();
        scene.install(request, Arc::clone(rig), binding)
    }

    #[test]
    fn the_last_requested_bind_wins_when_it_finishes_first() {
        let (scene, rig) = (scene(), rig([0; 3]));
        let older = scene.request(&rig);
        let newer = scene.request(&rig);
        let newer = finish(&scene, newer, &rig);
        let older = finish(&scene, older, &rig);
        assert!(!scene.is_stale(newer.ticket));
        assert!(scene.is_stale(older.ticket));
    }

    #[test]
    fn the_last_requested_bind_wins_when_it_finishes_last() {
        let (scene, rig) = (scene(), rig([0; 3]));
        let older = scene.request(&rig);
        let newer = scene.request(&rig);
        let older = finish(&scene, older, &rig);
        assert!(scene.is_stale(older.ticket), "a superseded bind is stale before the newer one lands");
        let newer = finish(&scene, newer, &rig);
        assert!(!scene.is_stale(newer.ticket));
    }

    #[test]
    fn changing_the_identity_makes_a_binding_stale() {
        let (scene, rig) = (scene(), rig([0; 3]));
        let bound = scene.bind(Arc::clone(&rig), Alignment::default()).unwrap();
        assert!(!scene.is_stale(bound.ticket));
        rig.set_identity(&vec![0.0; rig.model().identity_len()]).unwrap();
        assert!(scene.is_stale(bound.ticket));
        let rebound = scene.bind(Arc::clone(&rig), Alignment::default()).unwrap();
        assert!(!scene.is_stale(rebound.ticket));
    }

    #[test]
    fn region_opacity_needs_a_current_binding_and_a_region_the_rig_has() {
        let (scene, rig) = (scene(), rig([0, 0, 2]));
        assert_eq!(scene.set_region_opacity(1, Region::Bust, 0.5), Err(RegionError::Stale));
        let bound = scene.bind(Arc::clone(&rig), Alignment::default()).unwrap();
        assert_eq!(bound.regions, [true, false, true]);
        assert_eq!(scene.set_region_opacity(bound.ticket, Region::Bust, 0.5), Ok(()));
        assert_eq!(scene.set_region_opacity(bound.ticket, Region::RightHand, 0.0), Ok(()));
        assert_eq!(
            scene.set_region_opacity(bound.ticket, Region::LeftHand, 0.0),
            Err(RegionError::Unavailable)
        );
        let rebound = scene.bind(Arc::clone(&rig), Alignment::default()).unwrap();
        assert_eq!(scene.set_region_opacity(bound.ticket, Region::Bust, 1.0), Err(RegionError::Stale));
        assert_eq!(scene.set_region_opacity(rebound.ticket, Region::Bust, 1.0), Ok(()));
    }
}

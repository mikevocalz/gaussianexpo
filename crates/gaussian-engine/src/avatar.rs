//! One Avatar Bundle v1: its manifest, the device's splat cap, each asset's SHA-256, and the
//! profile of its rig.

use std::ffi::{CStr, CString};

use gaussian_core::{
    SourceAxes,
    glam::{Quat, Vec3},
};
use gaussian_gnm::Alignment;
use gaussian_io::Format;
use sha2::{Digest, Sha256};

use crate::manifest::{self, AvatarManifest, Payload};
use crate::{Rig, Scene};

/// The largest `manifest.json` accepted.
const MAX_MANIFEST_BYTES: usize = 64 * 1024;
/// The most bytes the assets of one bundle may add up to.
const MAX_ASSET_BYTES: u64 = 512 * 1024 * 1024;
/// The most texels in one dynamic basis.
const MAX_DYNAMIC_TEXELS: u64 = 16 * 1024 * 1024;

/// A device class, keyed as in the manifest's `targets`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Target {
    /// `visionOS27`.
    VisionOs27,
    /// `androidXR`.
    AndroidXr,
    /// `standalone`: a phone or tablet.
    Standalone,
}

impl Target {
    /// The most splats this class of device renders, whatever the bundle allows.
    #[must_use]
    pub const fn splat_cap(self) -> u32 {
        match self {
            Self::VisionOs27 => 150_000,
            Self::AndroidXr => 300_000,
            Self::Standalone => 400_000,
        }
    }

    fn policy(self, targets: &manifest::Targets) -> &manifest::Target {
        match self {
            Self::VisionOs27 => &targets.vision_o_s27,
            Self::AndroidXr => &targets.android_x_r,
            Self::Standalone => &targets.standalone,
        }
    }
}

/// The GNM rig a bundle drives, derived from the loaded rig (ADR 0003, D8).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Profile {
    /// 68 expressions and 4 joints.
    HeadV4,
    /// 383 expressions and 64 joints.
    BodyV4,
}

impl Profile {
    /// # Errors
    /// Returns [`AvatarError::ProfileUnsupported`] for any other pair of counts.
    pub fn of(rig: &Rig) -> Result<Self, AvatarError> {
        let expressions = rig.model().expression_len();
        let joints = rig.model().joint_names().len();
        match (expressions, joints) {
            (68, 4) => Ok(Self::HeadV4),
            (383, 64) => Ok(Self::BodyV4),
            _ => Err(AvatarError::ProfileUnsupported { expressions, joints }),
        }
    }
}

/// Why a bundle was refused.
#[derive(Debug, thiserror::Error)]
pub enum AvatarError {
    /// The manifest is not valid v1 JSON, or a field breaks a rule.
    #[error("invalid manifest: {0}")]
    Manifest(String),
    /// The cap passed by the app is not a positive whole number.
    #[error("maxSplatCount must be a positive whole number, not {0}")]
    MaxSplatCount(f64),
    /// The cloud has more splats than the target allows.
    #[error("{count} splats exceed the limit of {limit} for this target")]
    CloudTooLarge {
        /// The manifest's `splatCount`.
        count: u32,
        /// The smallest of the bundle's budget, the device cap and the app's cap.
        limit: u32,
    },
    /// The app delivered a different number of bytes than the manifest lists.
    #[error("{path}: received {received} bytes, the manifest lists {expected}")]
    AssetLength {
        /// The asset's name in the bundle.
        path: String,
        /// The length delivered.
        received: usize,
        /// The manifest's `bytes`.
        expected: u32,
    },
    /// An asset's SHA-256 differs from the manifest.
    #[error("{0}: SHA-256 does not match the manifest")]
    HashMismatch(String),
    /// An asset matched its digest but could not be decoded, or disagrees with the manifest.
    #[error("{path}: {message}")]
    File {
        /// The asset's name in the bundle.
        path: String,
        /// What went wrong.
        message: String,
    },
    /// The rig is neither Head v4 nor Body v4.
    #[error(
        "a rig with {expressions} expressions and {joints} joints is neither Head v4 (68 and 4) nor Body v4 (383 and 64)"
    )]
    ProfileUnsupported {
        /// The rig's expression count.
        expressions: usize,
        /// The rig's joint count.
        joints: usize,
    },
}

/// One asset to request from the app.
#[derive(Clone, Copy, Debug)]
pub struct Asset<'a> {
    /// The name in the bundle, such as `splats.ply`.
    pub path: &'a CStr,
    /// The exact length the manifest lists.
    pub bytes: u32,
}

/// A cloud and a rig that match their manifest. Bind them with [`Plan::alignment`].
pub struct Decoded {
    /// The cloud.
    pub scene: Scene,
    /// The rig.
    pub rig: Rig,
    /// The rig's profile.
    pub profile: Profile,
}

/// A manifest that passed every check that needs no asset, for one target.
#[derive(Debug)]
pub struct Plan {
    manifest: AvatarManifest,
    format: Format,
    axes: SourceAxes,
    splats: CString,
    rig: CString,
}

impl Plan {
    /// Checks `manifest` and the splat count for `target`, before any asset is read.
    ///
    /// `max_splat_count` may lower the target's cap; a higher value has no effect.
    ///
    /// # Errors
    /// [`AvatarError::Manifest`], [`AvatarError::MaxSplatCount`] or [`AvatarError::CloudTooLarge`].
    pub fn new(manifest: &[u8], target: Target, max_splat_count: Option<f64>) -> Result<Self, AvatarError> {
        let app_cap = match max_splat_count {
            None => u32::MAX,
            Some(cap) if cap >= 1.0 && cap.fract() == 0.0 => cap.min(f64::from(u32::MAX)) as u32,
            Some(cap) => return Err(AvatarError::MaxSplatCount(cap)),
        };
        if manifest.len() > MAX_MANIFEST_BYTES {
            return Err(AvatarError::Manifest(format!("larger than {MAX_MANIFEST_BYTES} bytes")));
        }
        let manifest: AvatarManifest =
            serde_json::from_slice(manifest).map_err(|error| AvatarError::Manifest(error.to_string()))?;
        manifest.check("manifest").and_then(|()| rules(&manifest)).map_err(AvatarError::Manifest)?;

        let policy = target.policy(&manifest.targets);
        let limit = policy.splat_budget.min(target.splat_cap()).min(app_cap);
        if manifest.splat_count > limit {
            return Err(AvatarError::CloudTooLarge { count: manifest.splat_count, limit });
        }
        if manifest.sh_degree < policy.sh_degree {
            return Err(AvatarError::Manifest("manifest.shDegree is below the target's".into()));
        }

        let format = if manifest.format == "spz" { Format::Spz } else { Format::Ply };
        let axes = if manifest.up_axis == "y-up" { SourceAxes::YUp } else { SourceAxes::YDown };
        let splats = CString::new(format!("splats.{}", manifest.format))
            .map_err(|error| AvatarError::Manifest(error.to_string()))?;
        Ok(Self { manifest, format, axes, splats, rig: c"rig.gnmpack".to_owned() })
    }

    /// The cloud to request.
    #[must_use]
    pub fn splats(&self) -> Asset<'_> {
        Asset { path: &self.splats, bytes: self.manifest.splats.bytes }
    }

    /// The rig to request.
    #[must_use]
    pub fn rig(&self) -> Asset<'_> {
        Asset { path: &self.rig, bytes: self.manifest.rig.bytes }
    }

    /// The manifest's placement of the cloud on the rig.
    #[must_use]
    pub fn alignment(&self) -> Alignment {
        let placement = &self.manifest.alignment;
        let rotation = &placement.rotation;
        let translation = &placement.translation;
        Alignment {
            scale: placement.scale as f32,
            rotation: Quat::from_xyzw(
                rotation.x as f32,
                rotation.y as f32,
                rotation.z as f32,
                rotation.w as f32,
            ),
            translation: Vec3::new(translation.x as f32, translation.y as f32, translation.z as f32),
        }
    }

    /// Checks the length and SHA-256 of both assets against the manifest, without decoding them.
    ///
    /// # Errors
    /// [`AvatarError::AssetLength`] or [`AvatarError::HashMismatch`].
    pub fn verify(&self, cloud: &[u8], pack: &[u8]) -> Result<(), AvatarError> {
        verify_asset(self.splats(), &self.manifest.splats, cloud)?;
        verify_asset(self.rig(), &self.manifest.rig, pack)
    }

    /// Verifies both assets against the manifest, then decodes them.
    ///
    /// # Errors
    /// [`AvatarError::AssetLength`], [`AvatarError::HashMismatch`], [`AvatarError::File`] or
    /// [`AvatarError::ProfileUnsupported`].
    pub fn decode(&self, cloud: &[u8], pack: &[u8]) -> Result<Decoded, AvatarError> {
        self.verify(cloud, pack)?;
        let file = |asset: Asset<'_>, message: String| AvatarError::File {
            path: asset.path.to_string_lossy().into_owned(),
            message,
        };

        let scene = Scene::decode(cloud, Some(self.format), self.axes)
            .map_err(|error| file(self.splats(), error.to_string()))?;
        let (count, degree) = (scene.cloud().len(), u32::from(scene.cloud().sh_degree()));
        let m = &self.manifest;
        if scene.skipped() != 0 || count != m.splat_count as usize || degree != m.sh_degree {
            let message = format!(
                "decoded {count} splats of degree {degree}, {} skipped; the manifest lists {} of degree {}",
                scene.skipped(),
                m.splat_count,
                m.sh_degree,
            );
            return Err(file(self.splats(), message));
        }
        let rig = Rig::from_pack(pack).map_err(|error| file(self.rig(), error.to_string()))?;
        let profile = Profile::of(&rig)?;
        Ok(Decoded { scene, rig, profile })
    }
}

fn verify_asset(asset: Asset<'_>, payload: &Payload, bytes: &[u8]) -> Result<(), AvatarError> {
    let path = || asset.path.to_string_lossy().into_owned();
    if bytes.len() != payload.bytes as usize {
        return Err(AvatarError::AssetLength {
            path: path(),
            received: bytes.len(),
            expected: payload.bytes,
        });
    }
    let digest = Sha256::digest(bytes);
    let hex = |b: u8| if b.is_ascii_digit() { b - b'0' } else { b - b'a' + 10 };
    let expected =
        payload.sha256.as_bytes().as_chunks::<2>().0.iter().map(|&[high, low]| hex(high) << 4 | hex(low));
    if digest.iter().copied().ne(expected) {
        return Err(AvatarError::HashMismatch(path()));
    }
    Ok(())
}

/// The v1 rules that span fields, which the schema cannot express.
fn rules(m: &AvatarManifest) -> Result<(), String> {
    let require = |ok: bool, field: &str| if ok { Ok(()) } else { Err(format!("manifest.{field}")) };
    let targets = &m.targets;
    require(targets.vision_o_s27.backend == "realitykit", "targets.visionOS27.backend")?;
    require(targets.vision_o_s27.buffer_padding == Some(256), "targets.visionOS27.bufferPadding")?;
    require(targets.android_x_r.backend == "openxr-vulkan", "targets.androidXR.backend")?;
    require(matches!(targets.standalone.backend.as_str(), "metal" | "vulkan"), "targets.standalone.backend")?;
    for (name, target) in [
        ("visionOS27", &targets.vision_o_s27),
        ("androidXR", &targets.android_x_r),
        ("standalone", &targets.standalone),
    ] {
        require(target.splat_budget > 0, &format!("targets.{name}.splatBudget"))?;
    }
    let r = &m.alignment.rotation;
    require(m.alignment.scale > 0.0, "alignment.scale")?;
    require((r.x.hypot(r.y).hypot(r.z).hypot(r.w) - 1.0).abs() < 1e-5, "alignment.rotation")?;
    require(m.refresh.sums.is_some() == m.refresh.decoder_sha256.is_some(), "refresh")?;
    require(m.splat_count > 0, "splatCount")?;
    require(m.splats.bytes > 0, "splats.bytes")?;
    require(m.rig.bytes > 0, "rig.bytes")?;
    require(u64::from(m.splats.bytes) + u64::from(m.rig.bytes) <= MAX_ASSET_BYTES, "assets")?;
    if let Some(d) = &m.dynamic {
        let texels = u64::from(d.width) * u64::from(d.height);
        require(d.rank > 0 && texels > 0 && texels <= MAX_DYNAMIC_TEXELS, "dynamic")?;
        require(u64::from(d.index.bytes) == u64::from(m.splat_count) * 4, "dynamic.index.bytes")?;
        require(u64::from(d.basis.bytes) == u64::from(d.rank) * texels * 7 * 4, "dynamic.basis.bytes")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::testing::{CLOUD, head, manifest, rig_pack};

    fn plan(m: &Value, target: Target, cap: Option<f64>) -> Result<Plan, AvatarError> {
        Plan::new(&serde_json::to_vec(m).unwrap(), target, cap)
    }

    #[test]
    fn loads_a_head_and_a_body() {
        for (pack, profile) in [(head(), Profile::HeadV4), (rig_pack([0; 3], 383, 64), Profile::BodyV4)] {
            let plan = plan(&manifest(&pack), Target::Standalone, None).unwrap();
            assert_eq!(plan.splats().path, c"splats.ply");
            assert_eq!(plan.splats().bytes as usize, CLOUD.len());
            assert_eq!(plan.rig().path, c"rig.gnmpack");
            let decoded = plan.decode(CLOUD, &pack).unwrap();
            assert_eq!(decoded.profile, profile);
            assert_eq!(decoded.scene.cloud().len(), 100);
        }
    }

    #[test]
    fn rejects_other_rigs() {
        let pack = rig_pack([0; 3], 68, 5);
        let plan = plan(&manifest(&pack), Target::Standalone, None).unwrap();
        assert!(matches!(
            plan.decode(CLOUD, &pack),
            Err(AvatarError::ProfileUnsupported { expressions: 68, joints: 5 })
        ));
    }

    #[test]
    fn caps_the_cloud_before_any_read() {
        let mut m = manifest(&head());
        m["splatCount"] = json!(150_001);
        m["targets"]["visionOS27"]["splatBudget"] = json!(200_000);
        assert!(matches!(
            plan(&m, Target::VisionOs27, None),
            Err(AvatarError::CloudTooLarge { count: 150_001, limit: 150_000 })
        ));
        assert!(plan(&m, Target::AndroidXr, None).is_ok());
        assert!(matches!(
            plan(&m, Target::AndroidXr, Some(150_000.0)),
            Err(AvatarError::CloudTooLarge { limit: 150_000, .. })
        ));
        m["targets"]["androidXR"]["splatBudget"] = json!(1000);
        assert!(matches!(
            plan(&m, Target::AndroidXr, Some(1e12)),
            Err(AvatarError::CloudTooLarge { limit: 1000, .. })
        ));
        for cap in [0.0, -1.0, 1.5, f64::NAN] {
            assert!(matches!(plan(&m, Target::AndroidXr, Some(cap)), Err(AvatarError::MaxSplatCount(_))));
        }
    }

    #[test]
    fn rejects_assets_that_differ_from_the_manifest() {
        let pack = head();
        let plan = plan(&manifest(&pack), Target::Standalone, None).unwrap();
        assert!(matches!(
            plan.decode(&CLOUD[1..], &pack),
            Err(AvatarError::AssetLength { expected, .. }) if expected as usize == CLOUD.len()
        ));
        let mut flipped = CLOUD.to_vec();
        *flipped.last_mut().unwrap() ^= 1;
        assert!(
            matches!(plan.decode(&flipped, &pack), Err(AvatarError::HashMismatch(path)) if path == "splats.ply")
        );
        let mut rig = pack.clone();
        rig[8] ^= 1;
        assert!(
            matches!(plan.decode(CLOUD, &rig), Err(AvatarError::HashMismatch(path)) if path == "rig.gnmpack")
        );
    }

    #[test]
    fn rejects_a_cloud_that_disagrees_with_the_manifest() {
        let pack = head();
        let mut m = manifest(&pack);
        m["splatCount"] = json!(99);
        let plan = plan(&m, Target::Standalone, None).unwrap();
        assert!(
            matches!(plan.decode(CLOUD, &pack), Err(AvatarError::File { path, .. }) if path == "splats.ply")
        );
    }

    #[test]
    fn names_the_broken_field() {
        let broken = |edit: &dyn Fn(&mut Value)| {
            let mut m = manifest(&head());
            edit(&mut m);
            match plan(&m, Target::Standalone, None) {
                Err(AvatarError::Manifest(message)) => message,
                other => panic!("expected an invalid manifest, got {other:?}"),
            }
        };
        assert!(broken(&|m| m["extra"] = json!(1)).contains("unknown field `extra`"));
        assert!(broken(&|m| m["version"] = json!(2)).ends_with("manifest.version"));
        assert!(broken(&|m| m["format"] = json!("splat")).ends_with("manifest.format"));
        assert!(broken(&|m| m["provenance"] = json!("  ")).ends_with("manifest.provenance"));
        assert!(broken(&|m| m["rig"]["sha256"] = json!("A".repeat(64))).ends_with("manifest.rig.sha256"));
        assert!(
            broken(&|m| m["targets"]["standalone"]["shDegree"] = json!(4))
                .ends_with("targets.standalone.shDegree")
        );
        assert!(
            broken(&|m| m["targets"]["visionOS27"]["backend"] = json!("metal"))
                .ends_with("visionOS27.backend")
        );
        assert!(broken(&|m| m["alignment"]["rotation"]["w"] = json!(0.5)).ends_with("alignment.rotation"));
        assert!(
            broken(&|m| m["refresh"]["decoderSha256"] = json!("0".repeat(64))).ends_with("manifest.refresh")
        );
        assert!(broken(&|m| m["shDegree"] = json!(1)).contains("below the target"));
        let long = serde_json::to_vec(&manifest(&head())).unwrap().len();
        assert!(
            broken(&|m| m["provenance"] = json!("x".repeat(MAX_MANIFEST_BYTES - long + 100)))
                .contains("larger than")
        );
    }
}

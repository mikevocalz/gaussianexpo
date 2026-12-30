//! Checks a bundle written by `fixture.mjs` or the sidecar pipeline with the engine's own rules.

use std::{env, fs, path::PathBuf};

use avatar_bundle::{AvatarManifest, Payload};
use gaussian_engine::{AvatarError, Plan, Target};
use sha2::{Digest, Sha256};

fn root() -> PathBuf {
    PathBuf::from(env::var_os("BUNDLE_FIXTURE").expect("set BUNDLE_FIXTURE to a bundle directory"))
}

fn matches(bytes: &[u8], payload: &Payload) -> bool {
    let hex: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    bytes.len() == payload.bytes as usize && hex == payload.sha256
}

#[test]
fn bundle_passes_every_target() {
    let root = root();
    let json = fs::read(root.join("manifest.json")).unwrap();
    let splats = fs::read(root.join("splats.ply")).unwrap();
    let rig = fs::read(root.join("rig.gnmpack")).unwrap();
    for target in [Target::VisionOs27, Target::AndroidXr, Target::Standalone] {
        let plan = Plan::new(&json, target, None).unwrap();
        plan.verify(&splats, &rig).unwrap();
        let mut flipped = splats.clone();
        flipped[0] ^= 1;
        assert!(matches!(plan.verify(&flipped, &rig), Err(AvatarError::HashMismatch(_))));
    }
    let manifest: AvatarManifest = serde_json::from_slice(&json).unwrap();
    if let Some(sums) = &manifest.refresh.sums {
        assert!(matches(&fs::read(root.join("refresh/sums.bin")).unwrap(), sums));
    }
    if let Some(tracks) = &manifest.face_tracks {
        assert!(matches(&fs::read(root.join("face_tracks.bin")).unwrap(), tracks));
    }
}

#[test]
fn edited_manifests_are_refused() {
    let json = fs::read(root().join("manifest.json")).unwrap();
    let mut manifest: serde_json::Value = serde_json::from_slice(&json).unwrap();
    manifest["extra"] = 1.into();
    let edited = serde_json::to_vec(&manifest).unwrap();
    assert!(matches!(Plan::new(&edited, Target::Standalone, None), Err(AvatarError::Manifest(_))));
}

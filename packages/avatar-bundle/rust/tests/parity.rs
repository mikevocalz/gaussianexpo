use std::{env, fs, path::PathBuf, sync::Arc};

use avatar_bundle::{AvatarManifest, Payload};
use gaussian_core::{Camera, SourceAxes, glam::Vec3};
use gaussian_engine::{Rig, Scene, SceneSync};
use gaussian_gnm::Alignment;
use gaussian_render::ImageRenderer;
use sha2::{Digest, Sha256};

fn verified(bytes: &[u8], meta: &Payload) -> bool {
    let hex: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    bytes.len() == meta.bytes as usize && hex == meta.sha256
}

#[test]
fn fixture_parity() {
    let root = PathBuf::from(env::var_os("BUNDLE_FIXTURE").expect("run fixture.mjs first"));
    let json = fs::read(root.join("manifest.json")).unwrap();
    let m: AvatarManifest = serde_json::from_slice(&json).unwrap();
    assert_eq!(m.version, 1);
    assert_eq!(m.format, "ply");
    assert_eq!(m.up_axis, "y-up");
    assert!(m.dynamic.is_none());
    assert_eq!(serde_json::from_str::<AvatarManifest>(&serde_json::to_string(&m).unwrap()).unwrap(), m);
    let cloud = fs::read(root.join("splats.ply")).unwrap();
    let pack = fs::read(root.join("rig.gnmpack")).unwrap();
    assert!(verified(&cloud, &m.splats) && verified(&pack, &m.rig));
    assert!(!verified(&cloud[1..], &m.splats));
    let original = include_bytes!("../../../../crates/gaussian-io/tests/fixtures/synthetic.ply");
    let mut renderer = ImageRenderer::new().unwrap();
    let camera = Camera::look_at(Vec3::Z * 10.0, Vec3::ZERO, Vec3::Y, 0.9, 1.0, 0.01, 100.0).unwrap();
    let mut render = |bytes: &[u8]| {
        let scene = Scene::decode(bytes, None, SourceAxes::YUp).unwrap();
        assert_eq!(scene.cloud().len(), m.splat_count as usize);
        assert_eq!(u32::from(scene.cloud().sh_degree()), m.sh_degree);
        let rig = Arc::new(Rig::from_pack(&pack).unwrap());
        scene.bind(rig, Alignment::default()).unwrap();
        SceneSync::default().sync(renderer.renderer(), Some(&scene)).unwrap();
        renderer.render(256, 256, &camera, [0.0, 0.0, 0.0, 1.0]).unwrap().pixels
    };
    let direct = render(original);
    assert!(direct.chunks_exact(4).any(|p| p[..3] != [0, 0, 0]));
    assert_eq!(direct, render(&cloud));
}

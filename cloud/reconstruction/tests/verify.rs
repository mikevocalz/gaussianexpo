use gaussian_reconstruction::verify;
use std::fs;

#[test]
fn checks_content_and_version() {
    let path = std::env::temp_dir().join(format!("gaussian-test-{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    let asset = serde_json::json!({"bytes":3,"sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"});
    let mut manifest = serde_json::json!({"version":1,"format":"ply","splatCount":150000,"splats":asset,"rig":asset});
    let write =
        |m: &serde_json::Value| fs::write(path.join("manifest.json"), m.to_string()).unwrap();
    write(&manifest);
    assert!(verify(&path).is_err());
    fs::write(path.join("splats.ply"), "abc").unwrap();
    fs::write(path.join("rig.gnmpack"), "abc").unwrap();
    verify(&path).unwrap();
    manifest["version"] = 2.into();
    write(&manifest);
    assert!(verify(&path).is_err());
    manifest["version"] = 1.into();
    write(&manifest);
    fs::write(path.join("rig.gnmpack"), "xyz").unwrap();
    assert!(verify(&path).is_err());
    fs::remove_dir_all(path).unwrap();
}

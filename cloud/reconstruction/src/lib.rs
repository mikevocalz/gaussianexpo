//! Trusted, single-session cloud worker. Network clients never supply paths.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read},
    path::Path,
    process::{Command, Stdio},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    version: u32,
    format: String,
    splat_count: u32,
    rig: Asset,
    splats: Asset,
}
#[derive(Deserialize)]
struct Asset {
    bytes: u64,
    sha256: String,
}

fn check_file(path: &Path, limit: u64) -> io::Result<fs::File> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > limit {
        return Err(io::Error::other("invalid file"));
    }
    fs::File::open(path)
}

fn verify_asset(path: &Path, asset: &Asset) -> io::Result<()> {
    let mut file = check_file(path, 256 << 20)?;
    let mut hash = Sha256::new();
    let size = io::copy(&mut file, &mut hash)?;
    if size != asset.bytes || format!("{:x}", hash.finalize()) != asset.sha256 {
        return Err(io::Error::other("invalid asset digest or size"));
    }
    Ok(())
}

/// Check the v1 GNM output before admitting it to mobile review.
pub fn verify(bundle: &Path) -> io::Result<()> {
    if !bundle.symlink_metadata()?.is_dir() {
        return Err(io::Error::other("invalid directory"));
    }
    let mut data = Vec::new();
    check_file(&bundle.join("manifest.json"), 64 << 10)?.read_to_end(&mut data)?;
    let m: Manifest = serde_json::from_slice(&data)?;
    if m.version != 1 || m.format != "ply" || m.splat_count != 150_000 {
        return Err(io::Error::other("unsupported bundle"));
    }
    verify_asset(&bundle.join("splats.ply"), &m.splats)?;
    verify_asset(&bundle.join("rig.gnmpack"), &m.rig)
}

/// Run the installed sidecar in a fresh staging directory, then publish atomically.
pub fn reconstruct(root: &Path, models: &Path, python: &Path, sidecar: &Path) -> io::Result<()> {
    let result = root.join("result");
    let work = root.join("worker");
    if result.try_exists()? {
        return Err(io::Error::other("review already exists"));
    }
    let photos = ["front", "left45", "right45"].map(|name| root.join(name));
    for p in &photos {
        check_file(p, 24 << 20)?;
    }
    fs::create_dir(&work)?;
    let stage = work.join("result");
    let run = || -> io::Result<()> {
        let status = Command::new(python)
            .arg(sidecar.join("reconstruct_head.py"))
            .arg("--models")
            .arg(models)
            .arg("--out")
            .arg(&stage)
            .args(["--budget", "150000"])
            .args(photos)
            .env_remove("STUDIO_TOKEN")
            .env_remove("AVATAR_READ_TOKEN")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        if !status.success() {
            return Err(io::Error::other("fit failed"));
        }
        verify(&stage.join("bundle"))?;
        fs::rename(&stage, result)
    };
    let outcome = run();
    fs::remove_dir_all(work)?;
    outcome
}

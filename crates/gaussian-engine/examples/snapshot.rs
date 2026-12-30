//! Renders a scene to PNG files without a window, and times each stage.
//!
//! ```sh
//! cargo run --release -p gaussian-engine --example snapshot -- <splats> <out-prefix> [rig.gnmpack]
//! ```

use std::{error::Error, fs, path::Path, sync::Arc, time::Instant};

use gaussian_core::{Camera, SourceAxes, glam::Vec3};
use gaussian_engine::{Frame, Rig, Scene, SceneSync};
use gaussian_gnm::{Alignment, Region};
use gaussian_io::Format;
use gaussian_render::{Image, ImageRenderer};

fn save(path: &str, image: &Image) -> Result<(), Box<dyn Error>> {
    let mut encoder = png::Encoder::new(fs::File::create(path)?, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&image.pixels)?;
    println!("wrote {path}");
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [splats, prefix, rig @ ..] = arguments.as_slice() else {
        return Err("usage: snapshot <splats> <out-prefix> [rig.gnmpack]".into());
    };
    let format = Path::new(splats).extension().is_some_and(|e| e == "splat").then_some(Format::Splat);
    let axes = if rig.is_empty() { SourceAxes::YDown } else { SourceAxes::YUp };
    let started = Instant::now();
    let scene = Scene::decode(&fs::read(splats)?, format, axes)?;
    println!("decode: {} splats in {:.1?}", scene.cloud().len(), started.elapsed());

    let bounds = scene.bounds();
    let target = bounds.min.midpoint(bounds.max);
    let distance = bounds.min.distance(bounds.max) * 1.25;
    let mut renderer = ImageRenderer::new()?;
    let mut sync = SceneSync::default();
    let mut shoot = |name: &str, scene: &Scene, turn: f32| -> Result<(), Box<dyn Error>> {
        let eye = target + Vec3::new(turn.sin(), 0.1, turn.cos()) * distance;
        let camera = Camera::look_at(eye, target, Vec3::Y, 0.7, 1.0, 0.01, distance * 10.0)
            .ok_or("scene has no extent")?;
        let started = Instant::now();
        sync.sync(renderer.renderer(), Some(scene))?;
        println!("{name}: updated in {:.1?}", started.elapsed());
        save(&format!("{prefix}-{name}.png"), &renderer.render(1024, 1024, &camera, [0.09, 0.09, 0.11, 1.0])?)
    };
    let [rig] = rig else {
        return shoot("front", &scene, 0.0);
    };

    let rig = Arc::new(Rig::from_pack(&fs::read(rig)?)?);
    let started = Instant::now();
    let bound = scene.bind(Arc::clone(&rig), Alignment::default())?;
    println!("bind: {:.1?}, furthest splat {:.2} mm", started.elapsed(), bound.max_distance * 1e3);
    shoot("rest", &scene, 0.0)?;

    let mut rotations = vec![0.0; rig.model().joint_names().len() * 3];
    for (joint, name) in rig.model().joint_names().iter().enumerate() {
        let angles = match name.as_str() {
            "head" => [0.12, 0.0, 0.35],
            "neck" => [0.05, 0.0, 0.15],
            "left_arm" | "right_arm" => [0.7, 0.0, 0.3],
            "left_elbow" | "right_elbow" => [0.0, 2.15, 0.0],
            name if name.contains("_hand_") && !name.contains("thumb") && !name.ends_with('4') => {
                [-0.35, 0.0, 0.0]
            }
            _ => [0.0; 3],
        };
        rotations[joint * 3..][..3].copy_from_slice(&angles);
    }
    let mut expression = vec![0.0; rig.model().expression_len()];
    expression[200] = 2.5;
    expression[201] = -2.0;
    rig.commit_frame(Frame {
        expression: Some(&expression),
        rotations: Some(&rotations),
        translation: None,
    })?;
    shoot("posed", &scene, 0.0)?;
    shoot("side", &scene, 0.9)?;
    scene.set_region_opacity(bound.ticket, Region::LeftHand, 0.0)?;
    shoot("hand-hidden", &scene, 0.0)
}

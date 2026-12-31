//! Times the per-frame work of a bound persona at the bundle policy's splat budgets.
//!
//! `npm run bench`, or `cargo bench -p gaussian-gnm --bench budgets`
//!
//! Reads the pack `npm run gnm:fetch` writes, or the one `GNM_PACK` names. Relative paths start at
//! the repository root, because Cargo runs benches from the crate's directory.
//!
//! Splats are spread over the persona's rest surface, so binding and placement see the same mesh as
//! a real avatar.

use std::{
    env, fs,
    hint::black_box,
    path::Path,
    process::ExitCode,
    time::{Duration, Instant},
};

use gaussian_core::{Camera, DepthSorter, GaussianCloud, GaussianSplat, glam::Vec3};
use gaussian_gnm::{Alignment, GnmModel, GnmState, SurfaceBinding};

/// The splat caps in the bundle policy.
const BUDGETS: [usize; 3] = [150_000, 300_000, 400_000];

/// Stops sampling once this much time is spent, after at least `MIN_SAMPLES`.
const TIME_PER_CASE: Duration = Duration::from_secs(2);
const MIN_SAMPLES: usize = 5;
const MAX_SAMPLES: usize = 200;

/// `SplitMix64`, so every run measures the same cloud.
struct Rng(u64);

impl Rng {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Runs `step` repeatedly and prints the median and fastest time.
fn measure(name: &str, mut step: impl FnMut()) {
    step();
    let mut samples = Vec::new();
    let start = Instant::now();
    while samples.len() < MIN_SAMPLES || (start.elapsed() < TIME_PER_CASE && samples.len() < MAX_SAMPLES) {
        let begin = Instant::now();
        step();
        samples.push(begin.elapsed());
    }
    samples.sort();
    let ms = |d: Duration| d.as_secs_f64() * 1e3;
    println!(
        "{name:<24} median {:>9.3} ms   fastest {:>9.3} ms   {} samples",
        ms(samples[samples.len() / 2]),
        ms(samples[0]),
        samples.len()
    );
}

/// `count` small splats on random points of the rest surface, pushed slightly off it.
fn cloud(model: &GnmModel, rest: &[Vec3], count: usize) -> GaussianCloud {
    let mut rng = Rng(7);
    let triangles = model.triangles();
    let mut cloud = GaussianCloud::with_capacity(0, count);
    while cloud.len() < count {
        let index = ((rng.unit() * triangles.len() as f32) as usize).min(triangles.len() - 1);
        let [a, b, c] = triangles[index].map(|v| rest[v as usize]);
        let (mut u, mut v) = (rng.unit(), rng.unit());
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        let normal = (b - a).cross(c - a).normalize_or_zero();
        let position = a + (b - a) * u + (c - a) * v + normal * (rng.unit() * 0.004);
        let splat = GaussianSplat {
            position: position.to_array(),
            scale: [0.003; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            opacity: 0.8,
            color_dc: [0.0; 3],
        };
        cloud.push(splat, &[]).expect("generated splats are valid");
    }
    cloud
}

fn main() -> ExitCode {
    let pack = env::var_os("GNM_PACK").unwrap_or_else(|| "example/assets/persona.gnmpack".into());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(pack);
    let model = match fs::read(&path)
        .map_err(|e| e.to_string())
        .and_then(|b| GnmModel::from_pack(&b).map_err(|e| e.to_string()))
    {
        Ok(model) => model,
        Err(error) => {
            eprintln!("cannot load {}: {error}", path.display());
            eprintln!("run `npm run gnm:fetch`, or set GNM_PACK to a .gnmpack file");
            return ExitCode::FAILURE;
        }
    };
    let mut state = GnmState::new(&model);
    let rest = state.rest_vertices().to_vec();
    println!(
        "{} vertices, {} triangles, {} expression channels",
        rest.len(),
        model.triangles().len(),
        model.expression_len()
    );

    // Each step changes the expression, so evaluation never takes the unchanged-frame shortcut.
    let mut expression = vec![0.0; model.expression_len()];
    let mut tick = 0usize;
    measure("evaluate rig", || {
        tick += 1;
        let channels = expression.len();
        let weight = &mut expression[tick % channels];
        *weight = if *weight > 0.4 { 0.2 } else { 0.6 };
        state.set_expression(&model, &expression).expect("expression has the rig's length");
        black_box(state.evaluate(&model));
    });
    let posed = state.vertices().to_vec();

    let (low, high) = rest
        .iter()
        .fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    let center = (low + high) * 0.5;
    let distance = (high - low).max_element() * 2.0;
    let camera =
        Camera::look_at(center + Vec3::Z * distance, center, Vec3::Y, 0.8, 1.0, 0.05, distance * 4.0)
            .expect("the persona has a size");
    let view = camera.view;

    for count in BUDGETS {
        let cloud = cloud(&model, &rest, count);
        let thousands = count / 1000;
        let mut binding = None;
        measure(&format!("bind {thousands}k"), || {
            binding = Some(
                SurfaceBinding::new(&cloud, &model, &rest, Alignment::default()).expect("the persona binds"),
            );
        });
        let binding = binding.expect("measure runs at least once");
        measure(&format!("place {thousands}k"), || {
            black_box(binding.placements(&model, &posed).flatten().count());
        });
        let mut sorter = DepthSorter::default();
        measure(&format!("sort {thousands}k"), || {
            black_box(sorter.sort(&view, cloud.splats().iter().map(|s| s.position)).len());
        });
    }
    ExitCode::SUCCESS
}

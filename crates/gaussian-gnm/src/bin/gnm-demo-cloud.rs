//! Samples splats from the GNM mesh, so that the example runs without a capture of a person.
//!
//! The result is a shaded mannequin. It tests binding and rendering, not likeness.

use std::{error::Error, fs, io::Cursor, process::ExitCode};

use gaussian_core::glam::{Mat3, Quat, Vec3};
use gaussian_gnm::{GnmModel, GnmState, read_vertex_groups};

const DEFAULT_SPLATS: usize = 200_000;
const SKIN: Vec3 = Vec3::new(0.62, 0.42, 0.32);
const GROUPS: [&str; 9] =
    ["head", "eye_exteriors", "scleras", "irises", "pupils", "teeth", "tongue", "upper_lip", "lower_lip"];

/// Small deterministic generator (Weyl sequence with a `SplitMix64` finalizer).
struct Random(u64);

impl Random {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1_u32 << 24) as f32
    }
}

fn run(input: &str, output: &str, splats: usize) -> Result<(), Box<dyn Error>> {
    let bytes = fs::read(input)?;
    let body = GnmModel::from_npz(Cursor::new(&bytes))?;
    let groups = read_vertex_groups(Cursor::new(&bytes), GROUPS)?;
    let persona = body.cropped_to_persona();

    // The crop keeps vertex order, so a single pass finds each vertex in the full body.
    let full = GnmState::new(&body);
    let mut remaining = full.rest_vertices().iter().enumerate();
    let rest = GnmState::new(&persona);
    let vertices = rest.rest_vertices();
    let source: Vec<usize> = vertices
        .iter()
        .filter_map(|vertex| remaining.find(|(_, other)| *other == vertex).map(|(index, _)| index))
        .collect();
    let group = |name: &str, vertex: u32| {
        let index = GROUPS.iter().position(|group| *group == name).expect("group is listed");
        groups[index][source[vertex as usize]]
    };

    let mut normals = vec![Vec3::ZERO; vertices.len()];
    for triangle in persona.triangles() {
        let [a, b, c] = triangle.map(|v| vertices[v as usize]);
        for vertex in triangle {
            normals[*vertex as usize] += (b - a).cross(c - a);
        }
    }

    // The head gets more splats per area than the rest, and corneas get none.
    let weighted: Vec<([u32; 3], f32, f32)> = persona
        .triangles()
        .iter()
        .filter(|triangle| group("eye_exteriors", triangle[0]) == 0.0)
        .map(|triangle| {
            let [a, b, c] = triangle.map(|v| vertices[v as usize]);
            let area = (b - a).cross(c - a).length() * 0.5;
            (*triangle, area, if group("head", triangle[0]) > 0.0 { 3.0 } else { 1.0 })
        })
        .collect();
    let total: f32 = weighted.iter().map(|(_, area, density)| area * density).sum();

    let mut random = Random(4);
    let mut file = Vec::with_capacity(splats * 32);
    let mut budget = 0.0;
    for (triangle, area, density) in weighted {
        budget += area * density / total * splats as f32;
        while budget >= 1.0 {
            budget -= 1.0;
            let (mut v, mut w) = (random.unit(), random.unit());
            if v + w > 1.0 {
                (v, w) = (1.0 - v, 1.0 - w);
            }
            let mix = [1.0 - v - w, v, w];
            let blend = |name| triangle.iter().zip(mix).map(|(i, m)| group(name, *i) * m).sum::<f32>();
            let interpolate = |values: &[Vec3]| {
                triangle.iter().zip(mix).map(|(i, m)| values[*i as usize] * m).sum::<Vec3>()
            };

            let position = interpolate(vertices);
            let normal = interpolate(&normals).normalize_or(Vec3::Z);
            let mut color = SKIN
                .lerp(Vec3::new(0.6, 0.31, 0.27), (blend("upper_lip") + blend("lower_lip")).min(1.0))
                .lerp(Vec3::splat(0.92), blend("scleras").max(blend("teeth")).min(1.0))
                .lerp(Vec3::new(0.66, 0.3, 0.3), blend("tongue").min(1.0))
                .lerp(Vec3::new(0.25, 0.14, 0.07), blend("irises").min(1.0))
                .lerp(Vec3::splat(0.02), blend("pupils").min(1.0));
            let key = normal.dot(Vec3::new(0.45, 0.55, 0.7).normalize()).max(0.0);
            let fill = normal.dot(Vec3::new(-0.8, 0.1, 0.5).normalize()).max(0.0);
            color *= 0.6 + 0.46 * key + 0.12 * fill;

            let spread = 1.1 * (total / (density * splats as f32)).sqrt();
            let x = normal.any_orthonormal_vector();
            let frame = Quat::from_mat3(&Mat3::from_cols(x, normal.cross(x), normal));
            for value in position.to_array().into_iter().chain([spread, spread, spread * 0.15]) {
                file.extend(value.to_le_bytes());
            }
            file.extend(color.to_array().map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
            file.push(250);
            file.extend(
                [frame.w, frame.x, frame.y, frame.z].map(|v| (v * 128.0 + 128.0).round().min(255.0) as u8),
            );
        }
    }
    fs::write(output, &file)?;
    println!("{output}: {} splats, {:.1} MB", file.len() / 32, file.len() as f64 / 1e6);
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (input, output, splats) = match arguments.as_slice() {
        [input, output] => (input, output, Some(DEFAULT_SPLATS)),
        [input, output, splats] => (input, output, splats.parse().ok()),
        _ => (&String::new(), &String::new(), None),
    };
    let Some(splats) = splats else {
        eprintln!("usage: gnm-demo-cloud <gnm_body.npz> <output.splat> [splats]");
        return ExitCode::FAILURE;
    };
    match run(input, output, splats) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("gnm-demo-cloud: {error}");
            ExitCode::FAILURE
        }
    }
}

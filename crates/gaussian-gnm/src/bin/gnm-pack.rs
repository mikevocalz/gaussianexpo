//! Converts Google's `gnm_body.npz` to the bust-and-hands `.gnmpack` that apps load.

use std::{error::Error, fs, io::Cursor, process::ExitCode};

use gaussian_gnm::GnmModel;

fn run(input: &str, output: &str, identity: Option<&str>) -> Result<(), Box<dyn Error>> {
    let body = GnmModel::from_npz(Cursor::new(fs::read(input)?))?;
    let mut persona = body.cropped_to_persona();
    if let Some(path) = identity {
        let coefficients = match path {
            "average" => vec![0.0; persona.identity_len()],
            path => fs::read(path)?.as_chunks().0.iter().copied().map(f32::from_le_bytes).collect(),
        };
        persona = persona.with_baked_identity(&coefficients)?;
    }
    let pack = persona.to_pack();
    fs::write(output, &pack)?;
    println!(
        "{output}: {} of {} vertices, {} triangles, {:.1} MB",
        persona.vertex_count(),
        body.vertex_count(),
        persona.triangles().len(),
        pack.len() as f64 / 1e6
    );
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [input, output] => run(input, output, None),
        [input, output, "--bake-identity", identity] => run(input, output, Some(identity)),
        _ => {
            eprintln!("usage: gnm-pack <gnm_body.npz> <output.gnmpack> [--bake-identity average|<f32 file>]");
            return ExitCode::FAILURE;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("gnm-pack: {error}");
            ExitCode::FAILURE
        }
    }
}

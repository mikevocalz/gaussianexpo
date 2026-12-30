use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).map(PathBuf::from).collect();
    let outcome = match args.as_slice() {
        [root, models, python, sidecar] => {
            gaussian_reconstruction::reconstruct(root, models, python, sidecar)
        }
        _ => {
            eprintln!("expected SESSION MODELS PYTHON SIDECAR");
            return ExitCode::FAILURE;
        }
    };
    match outcome {
        Ok(()) => {
            println!(r#"{{"stage":"review"}}"#);
            ExitCode::SUCCESS
        }
        Err(_) => {
            eprintln!(r#"{{"stage":"failed"}}"#);
            ExitCode::FAILURE
        }
    }
}

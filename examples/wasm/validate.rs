//! Demonstrate the reusable zero-import Wasmtime validator without worker IPC or CAD.
use forge_wasmtime_probe::SourceValidator;
use std::{env, fs::File, io::Read, path::Path, process::ExitCode};

fn main() -> ExitCode {
    match run() {
        Ok(result) => {
            println!("{result}");
            if result["ok"] == true { ExitCode::SUCCESS } else { ExitCode::from(1) }
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<serde_json::Value, String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() != 4 || args[0] != "--trusted-guest"
        || !(args[2] == "--syntax" || args[2] == "--model") {
        return Err("Usage: validate --trusted-guest LOCAL_BUILD.wasm (--syntax|--model) MODEL.py".into());
    }
    let guest = bounded_read(Path::new(&args[1]), 80 * 1024 * 1024)?;
    let source = String::from_utf8(bounded_read(Path::new(&args[3]), 64 * 1024)?)
        .map_err(|e| e.to_string())?;
    let mut validator = SourceValidator::from_trusted_wasm(&guest)?;
    let result = if args[2] == "--syntax" {
        validator.check_syntax(&source)
    } else {
        validator.evaluate_ir(&source)
    }.map_err(|e| e.to_string())?;
    Ok(result.result)
}

fn bounded_read(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    File::open(path).map_err(|e| e.to_string())?
        .take((limit + 1) as u64).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.is_empty() || bytes.len() > limit {
        return Err("Input size outside supported bounds".into());
    }
    Ok(bytes)
}

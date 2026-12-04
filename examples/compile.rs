//! Demonstrate the trusted-only native compile API with a local ForgeScript file.
use forge_runtime::{MAX_SOURCE_BYTES, Request, compile};
use std::{env, fs::File, io::Read, process::ExitCode, thread};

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
    if args.len() != 2 || args[0] != "--trusted-local" {
        return Err("Usage: compile --trusted-local MODEL.py (native execution is not a sandbox)".into());
    }
    let mut source = String::new();
    File::open(&args[1]).map_err(|e| e.to_string())?
        .take((MAX_SOURCE_BYTES + 1) as u64)
        .read_to_string(&mut source).map_err(|e| e.to_string())?;
    if source.len() > MAX_SOURCE_BYTES {
        return Err("Source exceeds 64 KiB".into());
    }
    thread::Builder::new().stack_size(32 * 1024 * 1024).spawn(move || {
        compile(&Request { source: &source, filename: "document://example/model.py" })
            .map_err(|e| e.0)
    }).map_err(|e| e.to_string())?
        .join().map_err(|_| "Interpreter thread panicked".to_owned())?
}

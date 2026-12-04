//! Independent consumer of the public contract and host library.
mod execution;
mod replay;
mod payload;
mod large_payload;
use forge_runtime::Request;
use forge_wasmtime_probe::SourceValidator;
use std::{fs::File, io::Read};

fn main() -> Result<(), String> {
    let path = std::env::args_os().nth(1).ok_or("Expected the trusted guest file")?;
    let mut guest = Vec::new();
    File::open(path)
        .map_err(|error| error.to_string())?
        .take(80 * 1024 * 1024 + 1)
        .read_to_end(&mut guest)
        .map_err(|error| error.to_string())?;
    if guest.len() > 80 * 1024 * 1024 {
        return Err("Guest exceeds size quota".into());
    }
    let request = Request {
        source: "from forge import Box\nmodel = Box(1,2,3)\n",
        filename: "document://consumer-smoke/model.py",
    };
    request.validate().map_err(|error| error.0)?;
    let mut validator = SourceValidator::from_trusted_wasm(&guest)?;
    let syntax = validator.check_syntax(request.source).map_err(|error| error.to_string())?;
    if syntax.result["ok"] != true || syntax.result["stage"] != "syntax" {
        return Err("Valid syntax failed".into());
    }
    let invalid = validator.check_syntax("model = Box(\n").map_err(|error| error.to_string())?;
    if invalid.result["ok"] != false || invalid.result["stage"] != "syntax" {
        return Err("Invalid syntax was not diagnosed".into());
    }
    let model = validator.evaluate_ir(request.source).map_err(|error| error.to_string())?;
    if model.result["ok"] != true || !model.result["ir"].is_object() {
        return Err("Model validation failed".into());
    }
    println!("Independent Git consumer passed three public validation API cases");
    let execution_guest=std::env::args_os().nth(2).ok_or("Expected the execution guest")?;
    let identity=std::env::args_os().nth(3).ok_or("Expected execution identity manifest")?;
    let report=std::env::args_os().nth(4).ok_or("Expected execution evidence path")?;
    let mode = std::env::args().nth(5);
    let input = std::env::args_os().nth(6);
    let output = std::env::args_os().nth(7);
    std::thread::Builder::new().stack_size(32*1024*1024)
        .spawn(move || {
            execution::qualify(execution_guest.clone().into(), identity.clone().into(), report.into())?;
            match (mode.as_deref(), input, output) {
                (Some("replay"), Some(input), Some(output)) => replay::qualify(execution_guest.into(), identity.into(), input.into(), output.into()),
                (Some("payload"), Some(input), Some(output)) => payload::qualify(execution_guest.into(), identity.into(), input.into(), output.into()),
                (Some("large"), Some(input), Some(output)) => {
                    let manifest=std::path::PathBuf::from(input);
                    let dir=manifest.parent().ok_or("Missing candidate directory")?;
                    payload::qualify(execution_guest.into(),identity.into(),dir.join("catalog-payload-audit.json"),dir.join("payload-boundary.json"))?;
                    large_payload::qualify(manifest,output.into())
                },
                (None, None, None) => Ok(()),
                _ => Err("Replay requires input and evidence paths".into()),
            }
        })
        .map_err(|e|e.to_string())?.join().map_err(|_|"Consumer execution thread panicked".to_owned())?
}

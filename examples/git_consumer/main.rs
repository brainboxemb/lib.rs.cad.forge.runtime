//! Independent consumer of the public contract and host library.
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
    println!("Independent Git consumer passed three public API cases");
    Ok(())
}

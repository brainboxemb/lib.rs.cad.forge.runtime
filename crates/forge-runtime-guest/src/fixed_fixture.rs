//! Historical fixed-fixture ABI, compiled only for explicit qualification.
use super::{USED,run_source};
use serde_json::Value;

const SOURCES: &str = include_str!("../tests/qualification/fixtures/sources.json");
const RUN: &str = "import encodings\nfrom _forge_runtime.runner import run\nresult = run(source, '<bundled>', False)";

// SAFETY: standalone unique ABI symbol, accepting no host pointers.
#[unsafe(no_mangle)]
pub extern "C" fn forge_fixed_fixture(index: u32, seed: u32) -> u32 {
    if seed == 0 || USED.with(|used| used.replace(true)) { return 1; }
    let Ok(data) = serde_json::from_str::<Value>(SOURCES) else { return 2; };
    let Some(fixture) = data.get(index as usize) else { return 2; };
    let Some(source) = fixture["source"].as_str() else { return 2; };
    let resource = fixture["resource"] == true;
    #[cfg(not(feature = "staged-callback"))]
    if fixture["stage"] == true { return 2; }
    let script = if fixture["stage"] == true {
        "import encodings\nfrom _forge_runtime.runner import run\nresult = run(source, '<bundled>', True)".to_owned()
    } else if fixture["ast"] == true {
        format!("__name__ = '_embedded_probe'\n{source}\nresult = json.dumps(result)\n")
    } else { RUN.to_owned() };
    run_source(source, seed, &script, resource)
}


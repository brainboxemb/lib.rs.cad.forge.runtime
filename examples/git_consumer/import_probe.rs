//! Branch-only experiment: existing frozen importlib, not a public bundle API.
use forge_wasmtime_probe::{SourceValidator,Value};

const PROBE:&str=r#"
import sys
from _frozen_importlib import ModuleSpec

NAMESPACE = "runtime_fixture_namespace"
SOURCES = {
    NAMESPACE + ".dimensions": ("document://project/dimensions.py", "def dimensions():\n    return (1, 2, 3)\n"),
    NAMESPACE + ".helper": ("document://project/helper.py", "from .dimensions import dimensions\nfrom forge import Box\ndef make():\n    return Box(*dimensions())\n"),
}

class MemoryLoader:
    def create_module(self, spec):
        return None

    def exec_module(self, module):
        filename, text = SOURCES[module.__name__]
        module.__file__ = filename
        exec(compile(text, filename, "exec"), module.__dict__)

class NamespaceLoader:
    def create_module(self, spec):
        return None

    def exec_module(self, module):
        module.__file__ = None

class MemoryFinder:
    def find_spec(self, fullname, path=None, target=None):
        if fullname == NAMESPACE:
            return ModuleSpec(fullname, NamespaceLoader(), is_package=True)
        if fullname in SOURCES:
            return ModuleSpec(fullname, MemoryLoader(), origin=SOURCES[fullname][0])
        return None

sys.meta_path.insert(0, MemoryFinder())
from runtime_fixture_namespace import helper
from runtime_fixture_namespace import helper as again
assert helper is again
assert sys.modules[NAMESPACE].__path__ == []
assert sys.modules[NAMESPACE].__file__ is None
assert helper.__package__ == NAMESPACE
assert helper.__file__ == "document://project/helper.py"
try:
    from runtime_fixture_namespace import absent
except ImportError:
    pass
else:
    raise AssertionError("Unexpected module")
model = helper.make()
"#;

pub fn qualify(validator:&mut SourceValidator,baseline:&Value)->Result<(),String>{
    let out=validator.evaluate_ir(PROBE).map_err(|e|e.to_string())?;
    println!("Namespace importer probe: {}",out.result);
    if out.result["ok"]!=true||out.result["ir"]!=*baseline{
        return Err(format!("In-memory module IR differs or import failed: {}",out.result));
    }
    let missing=validator.evaluate_ir("from runtime_fixture_namespace import helper\nmodel = helper.make()\n").map_err(|e|e.to_string())?;
    println!("Fresh-store missing module: {}",missing.result);
    if missing.result["ok"]!=false||!missing.result.to_string().contains("runtime_fixture_namespace"){
        return Err("Missing import did not fail after store reset".into());
    }
    let broken=PROBE.replace("return Box(*dimensions())","raise RuntimeError('HELPER_DIAGNOSTIC_MARKER')");
    let diagnostic=validator.evaluate_ir(&broken).map_err(|e|e.to_string())?;
    println!("Helper diagnostic location: {}",diagnostic.result);
    if diagnostic.result["ok"]!=false||!diagnostic.result.to_string().contains("HELPER_DIAGNOSTIC_MARKER"){
        return Err("Helper error was not retained".into());
    }
    let recovered=validator.evaluate_ir(PROBE).map_err(|e|e.to_string())?;
    if recovered.result["ok"]!=true||recovered.result["ir"]!=*baseline{
        return Err("Fresh module import recovery failed".into());
    }
    println!("Branch-only import feasibility: namespace, relative import, cache identity, IR equality, missing-module isolation and recovery passed");
    Ok(())
}

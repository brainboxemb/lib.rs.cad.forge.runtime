//! Native-first portable VM. Platform adapters own the worker/stack and host lifetime.
use crate::{Host, Request, RuntimeError};
use rustpython_vm::{Interpreter, compiler::Mode};
use serde_json::Value;
use std::{cell::RefCell, rc::Rc};

thread_local! {
    static HOST: RefCell<Option<Rc<dyn Host>>> = const { RefCell::new(None) };
}

/// Compile trusted source into Forge IR; the returned JSON includes diagnostics and output.
pub fn compile(request: &Request<'_>) -> Result<Value, RuntimeError> {
    run(request, None, RUNNER_SCRIPT)
}

/// Execute using the supplied host adapter. It must enforce authorization and rollback.
pub fn execute(request: &Request<'_>, host: Rc<dyn Host>) -> Result<Value, RuntimeError> {
    run(request, Some(host), RUNNER_SCRIPT)
}

const RUNNER_SCRIPT: &str = "import encodings\nfrom _forge_runtime.runner import run\nresult = run(source, filename, execute_model)";

fn run(request: &Request<'_>, host: Option<Rc<dyn Host>>, script: &str) -> Result<Value, RuntimeError> {
    request.validate()?;
    // The existing plugin owns its fixed-fixture/entropy policy. Do not claim WASM support
    // or expose caller-provided Python until its adapter is independently qualified.
    #[cfg(target_arch = "wasm32")]
    return Err(RuntimeError("WASM runtime adapter is not yet qualified".into()));
    #[cfg(not(target_arch = "wasm32"))]
    {
        let execute_model = host.is_some();
        let _guard = HostScope::enter(host)?;
        let mut settings = rustpython_vm::Settings::default();
        settings.isolated = true;
        settings.ignore_environment = true;
        settings.install_signal_handlers = false;
        settings.path_list.clear();
        settings.import_site = false;
        settings.user_site_directory = false;
        settings.write_bytecode = false;
        settings.allow_external_library = false;
        let builder = Interpreter::builder(settings);
        let host_module = _forge_host::module_def(&builder.ctx);
        let stdlib = rustpython_stdlib::stdlib_module_defs(&builder.ctx);
        builder.add_native_module(host_module)
            .add_native_modules(&stdlib)
            .add_frozen_modules(rustpython_vm::py_freeze!(dir = "frozen"))
            .build().enter(|vm| {
                let scope = vm.new_scope_with_builtins();
                scope.globals.set_item("source", vm.ctx.new_str(request.source).into(), vm).map_err(|_| RuntimeError("Set source failed".into()))?;
                scope.globals.set_item("filename", vm.ctx.new_str(request.filename).into(), vm).map_err(|_| RuntimeError("Set filename failed".into()))?;
                scope.globals.set_item("execute_model", vm.ctx.new_bool(execute_model).into(), vm).map_err(|_| RuntimeError("Set mode failed".into()))?;
                let code = vm.compile(script, Mode::Exec, "<forge-runtime>")
                    .map_err(|e| RuntimeError(format!("Runner compile failed: {e:?}")))?;
                vm.run_code_obj(code, scope.clone()).map_err(|error| {
                    let mut traceback = String::new();
                    let _ = vm.write_exception(&mut traceback, &error);
                    RuntimeError(format!("Embedded Python failed: {traceback}"))
                })?;
                let result = scope.globals.get_item("result", vm).map_err(|_| RuntimeError("Missing runtime result".into()))?;
                let text = result.str(vm).map_err(|_| RuntimeError("Invalid runtime result".into()))?;
                serde_json::from_str(text.to_str().ok_or_else(|| RuntimeError("Runtime result is not UTF-8".into()))?)
                    .map_err(|e| RuntimeError(e.to_string()))
            })
    }
}

struct HostScope;
impl HostScope {
    fn enter(host: Option<Rc<dyn Host>>) -> Result<Self, RuntimeError> {
        HOST.with(|slot| {
            let mut slot = slot.try_borrow_mut().map_err(|_| RuntimeError("Host callback already active".into()))?;
            if slot.is_some() { return Err(RuntimeError("Nested host scope".into())); }
            *slot = host;
            Ok(Self)
        })
    }
}
impl Drop for HostScope {
    fn drop(&mut self) { HOST.with(|slot| { *slot.borrow_mut() = None; }); }
}

#[rustpython_vm::pymodule]
mod _forge_host {
    use super::HOST;
    use crate::HostError;
    use rustpython_vm::{PyResult, VirtualMachine};

    #[pyfunction]
    fn call(name: String, args: String, vm: &VirtualMachine) -> PyResult<String> {
        let params = serde_json::from_str(&args).map_err(|e| vm.new_runtime_error(e.to_string()))?;
        HOST.with(|slot| {
            let slot = slot.try_borrow().map_err(|_| vm.new_runtime_error("Host callback already active"))?;
            let host = slot.as_ref().ok_or_else(|| vm.new_runtime_error("No host adapter"))?;
            host.call(&name, params).map(|value| value.to_string()).map_err(|error| match error {
                HostError::PermissionDenied(message) => vm.new_os_subtype_error(vm.ctx.exceptions.permission_error.to_owned(), None, message).upcast(),
                HostError::CommandFailed(message) => vm.new_runtime_error(message),
            })
        })
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::HostError;
    fn test_compile(source: &'static str) -> Value {
        std::thread::Builder::new().stack_size(32 * 1024 * 1024)
            .spawn(move || compile(&Request {source, filename:"document://test/model.py"}).unwrap())
            .unwrap().join().unwrap()
    }

    #[test]
    fn portable_imports_and_host_scope() {
        std::thread::Builder::new().stack_size(32 * 1024 * 1024).spawn(|| {
            use serde_json::json;
            struct Peer {
                calls: RefCell<Vec<String>>,
            }
            impl Host for Peer {
                fn call(&self, command: &str, params: Value) -> Result<Value, HostError> {
                    self.calls.borrow_mut().push(command.to_owned());
                    if command == "stub.echo" { Ok(params) } else { Err(HostError::PermissionDenied("Denied by test peer".into())) }
                }
            }
            let request = Request {source:"pass",filename:"document://test/model.py"};
            let peer = Rc::new(Peer {calls:RefCell::new(Vec::new())});
            let script = r#"
import encodings
import ast, json, math, contextlib, contextvars, dataclasses, enum, typing
from _io import BytesIO, StringIO
from cbpf import Box, Sketch, Component
from fnmatch import fnmatchcase
assert fnmatchcase('Edge12', 'Edge*')
assert not fnmatchcase('edge12', 'Edge*')
from _forge_host import call
assert ast.parse("a=1")
assert math.sqrt(9) == 3
assert BytesIO(b"abc").read() == b"abc"
assert StringIO("abc").read() == "abc"
import sys
if sys.platform == "win32":
    import codecs
    from encodings._win_cp_codecs import create_win32_code_page_codec
    assert create_win32_code_page_codec(1252).encode("é")[0] == b"\xe9"
    assert codecs.decode(b"\xe9", "cp1252") == "é"
    for encoding in ("mbcs", "oem"):
        assert codecs.decode(codecs.encode("Forge", encoding), encoding) == "Forge"
assert json.loads(call("stub.echo", '{"value":42}')) == {"value":42}
try:
    call("stub.denied", "{}")
except PermissionError as error:
    assert "Denied by test peer" in str(error)
else:
    raise AssertionError("Denied callback succeeded")
result = json.dumps({"ok":True})
"#;
            let value = run(&request, Some(peer.clone()), script).unwrap();
            assert_eq!(value, json!({"ok":true}));
            assert_eq!(*peer.calls.borrow(), ["stub.echo", "stub.denied"]);
            let missing = run(&request, None, "import encodings\nfrom _forge_host import call\ncall('stub.echo', '{}')\nresult='{}'");
            assert!(missing.is_err());
            assert_eq!(peer.calls.borrow().len(), 2);
        }).unwrap().join().unwrap();
    }

    #[test]
    fn frozen_forge_and_log() {
        let value = test_compile("from cbpf import Box\nprint('café')\nwidth_mm=20\nmodel=Box(width_mm,10,5)\n");
        assert_eq!(value["ok"], true, "{value}");
        assert!(value["log"]["text"].as_str().unwrap().contains("café"));
        assert!(value["ir"]["parameters"].as_array().unwrap().iter().any(|p| p["name"] == "width_mm"));
    }

    #[test]
    fn actual_forge_execution_with_scripted_host() {
        std::thread::Builder::new().stack_size(32 * 1024 * 1024).spawn(|| {
            use serde_json::json;
            struct Peer {
                deny: bool,
                calls: RefCell<Vec<String>>,
            }
            impl Host for Peer {
                fn call(&self, command: &str, params: Value) -> Result<Value, HostError> {
                    self.calls.borrow_mut().push(command.to_owned());
                    match command {
                        "solid.box" => {
                            assert_eq!(params["length"].as_f64(), Some(60.0));
                            assert_eq!(params["width"].as_f64(), Some(40.0));
                            assert_eq!(params["height"].as_f64(), Some(10.0));
                            if self.deny {
                                return Err(HostError::PermissionDenied("test host policy".into()));
                            }
                            Ok(json!({"created_bodies":["FixtureBody"],"changed_bodies":[],
                                      "removed_bodies":[],"bodies":["FixtureBody"]}))
                        }
                        "inspect.measure" => {
                            assert_eq!(params, json!({}));
                            Ok(json!({"body_count":1,"bodies":[{"name":"FixtureBody","closed":true,
                                "volume_mm3":24000.0,"bbox":{"min":[0,0,0],"max":[60,40,10]}}]}))
                        }
                        other => panic!("Unexpected command {other}"),
                    }
                }
            }
            let request = Request {source:"from cbpf import Box\nmodel = Box(60,40,10)\n",filename:"document://test/model.py"};
            let peer = Rc::new(Peer {deny:false,calls:RefCell::new(Vec::new())});
            let result = execute(&request, peer.clone()).unwrap();
            assert_eq!(result["ok"], true, "{result}");
            assert_eq!(result["bodies"], json!(["FixtureBody"]));
            assert_eq!(result["volumes_mm3"][0].as_f64(), Some(24000.0));
            assert_eq!(*peer.calls.borrow(), ["solid.box","inspect.measure"]);
            let denied = Rc::new(Peer {deny:true,calls:RefCell::new(Vec::new())});
            let result = execute(&request, denied.clone()).unwrap();
            assert_eq!(result["ok"], false, "{result}");
            assert_eq!(result["diagnostic"]["code"], "BACKEND_PERMISSION_DENIED");
            assert_eq!(result["diagnostic"]["details"]["operation"], "solid.box");
            assert_eq!(*denied.calls.borrow(), ["solid.box"]);
        }).unwrap().join().unwrap();
    }

    // The standard libtest harness schedules these independent partitions.
    // Every model still receives a fresh interpreter and an exact IR comparison.
    const PARITY_PARTITIONS: usize = 4;

    #[test]
    fn pinned_forge_models_match_independent_cpython_0() {
        verify_pinned_forge_models(0);
    }

    #[test]
    fn pinned_forge_models_match_independent_cpython_1() {
        verify_pinned_forge_models(1);
    }

    #[test]
    fn pinned_forge_models_match_independent_cpython_2() {
        verify_pinned_forge_models(2);
    }

    #[test]
    fn pinned_forge_models_match_independent_cpython_3() {
        verify_pinned_forge_models(3);
    }

    fn verify_pinned_forge_models(partition: usize) {
        assert!(partition < PARITY_PARTITIONS);
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("build/ir-references.json");
        let text = std::fs::read_to_string(path).expect("Run the references action before runtime tests");
        let data: Value = serde_json::from_str(&text).unwrap();
        let cases = data["cases"].as_array().unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let inventory: Value = serde_json::from_slice(&std::fs::read(root.join("runtime/sources.json")).unwrap()).unwrap();
        let policy: Value = serde_json::from_slice(&std::fs::read(root.join("runtime/reference-cases.json")).unwrap()).unwrap();
        assert_eq!(data["forge"], inventory["forge"]["commit"]);
        let mut names: Vec<_> = inventory["forge"]["fixtures"].as_array().unwrap().iter()
            .filter_map(|row| row["target"].as_str().unwrap().strip_suffix("/model.py"))
            .collect();
        assert!(policy["required_models"].as_array().unwrap().iter().all(|v| names.contains(&v.as_str().unwrap())));
        names.extend(policy["derived_models"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()));
        names.sort_unstable();
        assert!(!names.is_empty() && names.windows(2).all(|pair| pair[0] != pair[1]));
        assert_eq!(data["case_names"], serde_json::json!(names));
        assert_eq!(cases.iter().map(|row| row["name"].as_str().unwrap()).collect::<Vec<_>>(), names);
        let total = cases.len();
        let cases: Vec<_> = cases.iter().skip(partition).step_by(PARITY_PARTITIONS).cloned().collect();
        assert_eq!(cases.len(), (total + PARITY_PARTITIONS - 1 - partition) / PARITY_PARTITIONS);
        let failures = std::thread::Builder::new().stack_size(32 * 1024 * 1024).spawn(move || {
            let mut failures = Vec::new();
            for case in cases {
                let name = case["name"].as_str().unwrap();
                let source = case["source"].as_str().unwrap();
                match compile(&Request {source, filename:"<bundled>"}) {
                    Ok(value) if value["ok"] == true && value["ir"] == case["expected_ir"] => {
                        println!("Embedded IR verified: {name}");
                    }
                    Ok(value) => failures.push(serde_json::json!({"name":name,
                        "expected":case["expected_ir"], "actual":value})),
                    Err(error) => failures.push(serde_json::json!({"name":name, "error":error.0})),
                }
            }
            failures
        }).unwrap().join().unwrap();
        assert!(failures.is_empty(), "Independent Forge IR parity partition {partition}: {failures:#?}");
    }

    #[test]
    fn embedded_ast_matches_cpython_locations() {
        let value = std::thread::Builder::new().stack_size(32 * 1024 * 1024).spawn(|| {
            let script = concat!("__name__ = '_embedded_probe'\n", include_str!("../tests/fixtures/source_locations.py"),
                                 "\nresult = json.dumps(result)\n");
            run(&Request {source:"pass",filename:"document://test/model.py"}, None, script).unwrap()
        }).unwrap().join().unwrap();
        assert_eq!(value, serde_json::json!({
            "syntax_unclosed":["document://test/model.py",2],
            "syntax_invalid":["document://test/model.py",3],
            "plain_ast":[2], "generated_ast":[2], "nested_ast":[4,3]
        }), "Embedded AST locations must match the independent CPython fixture");
    }

    #[test]
    fn strict_diagnostics() {
        let cases = [
            ("from cbpf import Box\nmodel = Box(\n", "MODEL_SYNTAX_ERROR", 2),
            ("from cbpf import MissingSymbol\n", "API_SYMBOL_UNAVAILABLE", 1),
            ("raise RuntimeError('failed')\n", "MODEL_EXECUTION_ERROR", 1),
            ("from cbpf import Box\nmodel = Box(0,2,3)\n", "INVALID_DIMENSION", 2),
            ("from cbpf import Box\nwidth_mm=60\nwidth_mm=40\nmodel=Box(width_mm,40,10)\n", "PARAMETER_REASSIGNMENT", 3),
        ];
        let mut failures = Vec::new();
        for (source, code, line) in cases {
            let value = test_compile(source);
            let d = &value["diagnostic"];
            if value["ok"] != false || d["code"] != code || d["location"]["line"] != line || d["location"]["path"] != "document://test/model.py" {
                failures.push(value);
            }
        }
        if !failures.is_empty() {
            let origins = std::thread::Builder::new().stack_size(32 * 1024 * 1024).spawn(|| {
                run(&Request {source:"pass",filename:"document://test/model.py"}, None, include_str!("../python/diagnostic_probe.py"))
            }).unwrap().join().unwrap();
            panic!("Strict diagnostic mismatches: {failures:#?}; raw VM source locations: {origins:#?}");
        }
    }
}

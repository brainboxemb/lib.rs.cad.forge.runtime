//! Shared WASM VM; bounded source input is the ordinary build.
use rustpython_vm::{Interpreter, compiler::Mode};
use std::cell::{Cell, RefCell};

#[cfg(not(target_arch = "wasm32"))]
compile_error!("Build for wasm32-unknown-unknown only.");

#[cfg(all(feature = "source-input", feature = "fixed-fixtures"))]
compile_error!("Select only one guest source ABI");
#[cfg(not(any(feature = "source-input", feature = "fixed-fixtures")))]
compile_error!("Select source-input or fixed-fixtures");
#[cfg(feature = "fixed-fixtures")]
mod fixed_fixture;
#[cfg(feature = "source-input")]
mod source_input;
#[cfg(all(feature = "project-source", feature = "staged-callback", not(feature = "large-payload")))]
compile_error!("Project execution requires negotiated transport");
#[cfg(feature = "project-source")]
#[path = "../../../src/project_source.rs"]
mod project_source;
#[cfg(feature = "project-source")]
mod project_input;
#[cfg(all(feature = "source-input",any(not(feature = "staged-callback"),feature = "unified-validation")))]
#[path = "../../../src/syntax.rs"]
mod syntax;
#[cfg(feature = "staged-callback")]
mod staged_guest;
#[cfg(feature = "large-payload")]
#[path="../../../src/transport_limits.rs"]
mod transport_limits;
#[cfg(feature = "large-payload")]
mod transport_config;

thread_local! {
    static USED: Cell<bool> = const { Cell::new(false) };
    static RESULT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn run_source(source:&str,seed:u32,script:&str,resource:bool)->u32 {
    run_source_with_host(source,seed,script,resource,cfg!(feature="staged-callback"))
}

fn run_source_with_host(source:&str,seed:u32,script:&str,resource:bool,host:bool)->u32 {
    #[cfg(not(feature="staged-callback"))]
    let _=host;
    #[cfg(not(feature = "fixed-fixtures"))]
    let _ = resource;
    let mut settings = rustpython_vm::Settings::default();
    settings.hash_seed = Some(seed);
    settings.isolated = true;
    settings.ignore_environment = true;
    settings.install_signal_handlers = false;
    settings.path_list.clear();
    settings.import_site = false;
    settings.user_site_directory = false;
    settings.write_bytecode = false;
    settings.allow_external_library = false;
    let builder = Interpreter::builder(settings);
    #[cfg(feature = "staged-callback")]
    let builder = if host { let module = staged_guest::_forge_host::module_def(&builder.ctx); builder.add_native_module(module) } else { builder };
    let stdlib = rustpython_stdlib::stdlib_module_defs(&builder.ctx);
    builder.add_native_modules(&stdlib)
        .add_frozen_modules(rustpython_vm::py_freeze!(dir = "frozen"))
        .build().enter(|vm| {
            let scope = vm.new_scope_with_builtins();
            if scope.globals.set_item("source", vm.ctx.new_str(source).into(), vm).is_err() { return 3; }
            let Ok(code) = vm.compile(script, Mode::Exec, "<forge-fixed-fixtures>") else { return 4; };
            #[cfg(feature = "fixed-fixtures")]
            if resource {
                // Execute a real Python prelude after VM boot and successful compilation.
                let Ok(prelude) = vm.compile("import encodings\nimport json\nassert sum([1, 2, 3]) == 6", Mode::Exec, "<resource-prelude>") else { return 4; };
                if vm.run_code_obj(prelude, scope.clone()).is_err() { return 5; }
                // Only fixed trusted resource cases can set this marker. The host
                // checks it after a trap; an initialization failure cannot pass.
                if store(format!("{{\"resource_ready\":{seed}}}"), 0) != 0 { return 7; }
            }
            if let Err(error) = vm.run_code_obj(code, scope.clone()) {
                let mut traceback = String::new();
                let _ = vm.write_exception(&mut traceback, &error);
                return store(serde_json::json!({"vm_error":traceback}).to_string(), 5);
            }
            let Ok(result) = scope.globals.get_item("result", vm) else { return 6; };
            let Ok(text) = result.str(vm) else { return 6; };
            let Some(text) = text.to_str() else { return 6; };
            store(text.to_owned(), 0)
        })
}

fn store(text: String, status: u32) -> u32 {
    if text.len() > 2 * 1024 * 1024 { return 7; }
    RESULT.with(|result| *result.borrow_mut() = text.into_bytes());
    status
}

// SAFETY: unique ABI symbols; the host checks offset and length against linear memory.
#[unsafe(no_mangle)]
pub extern "C" fn forge_fixed_result_ptr() -> u32 {
    RESULT.with(|result| result.borrow().as_ptr() as u32)
}
#[unsafe(no_mangle)]
pub extern "C" fn forge_fixed_result_len() -> u32 {
    RESULT.with(|result| result.borrow().len() as u32)
}

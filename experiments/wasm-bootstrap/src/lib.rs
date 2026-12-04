//! Fixed-source bootstrap experiment. No source input, CAD or host imports.
use rustpython_vm::{Interpreter, compiler::Mode};

#[cfg(not(target_arch = "wasm32"))]
compile_error!("Build the fixed probe for wasm32-unknown-unknown only.");

// SAFETY: this is the unique exported C ABI symbol of this standalone probe.
// The only input is a host-chosen nonzero seed; no pointers cross the boundary.
#[unsafe(no_mangle)]
pub extern "C" fn forge_fixed_bootstrap(seed: u32) -> u32 {
    if seed == 0 {
        return 1;
    }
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
    Interpreter::builder(settings)
        .add_frozen_modules(rustpython_vm::py_freeze!(dir = "embedded"))
        .build().enter(|vm| {
            let scope = vm.new_scope_with_builtins();
            let Ok(code) = vm.compile(include_str!("probe.py"), Mode::Exec, "<fixed-bootstrap>") else {
                return 2;
            };
            if vm.run_code_obj(code, scope.clone()).is_err() {
                return 3;
            }
            let Ok(result) = scope.globals.get_item("result", vm) else {
                return 4;
            };
            match result.str(vm) {
                Ok(value) if value.to_str() == Some("2400") => 0,
                _ => 5,
            }
        })
}

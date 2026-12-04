//! Fixed experimental guest bridge. Not registered in the ordinary zero-import guest.
#[rustpython_vm::pymodule]
pub(crate) mod _forge_host {
    use rustpython_vm::{PyResult, VirtualMachine};

    #[link(wasm_import_module = "forge_stage")]
    unsafe extern "C" {
        #[link_name = "call"]
        fn stage_call(command: u32, input: u32, len: u32, output: u32, capacity: u32) -> i32;
    }

    #[pyfunction]
    fn call(name: String, args: String, vm: &VirtualMachine) -> PyResult<String> {
        // Unknown command names deliberately reach the trusted host denial latch.
        let id = match name.as_str() {
            "solid.box" => 1,
            "inspect.measure" => 2,
            "parameters.add" => 3,
            "solid.hole" => 4,
            _ => 0,
        };
        let mut output = vec![0u8; 65536];
        // SAFETY: this is a synchronous wasm32 import. Both buffers are live,
        // disjoint and not moved for the call. The host independently checks
        // all ranges, lengths, command schema, capacity and transaction state.
        let size = unsafe {
            stage_call(id, args.as_ptr() as u32, args.len() as u32,
                       output.as_mut_ptr() as u32, output.len() as u32)
        };
        if size < 0 || size as usize > output.len() {
            return Err(vm.new_runtime_error("Host callback refused or failed"));
        }
        output.truncate(size as usize);
        String::from_utf8(output).map_err(|_| vm.new_runtime_error("Invalid host reply encoding"))
    }
}

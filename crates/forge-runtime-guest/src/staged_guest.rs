//! Named experimental guest bridge. Not registered in the ordinary zero-import guest.
#[rustpython_vm::pymodule]
pub(crate) mod _forge_host {
    use rustpython_vm::{PyResult, VirtualMachine};

    #[link(wasm_import_module = "forge_stage")]
    unsafe extern "C" {
        #[link_name = "call"]
        fn stage_call(name: u32, name_len: u32, input: u32, len: u32, output: u32, capacity: u32) -> i32;
    }

    #[pyfunction]
    fn call(name: String, args: String, vm: &VirtualMachine) -> PyResult<String> {
        #[cfg(feature="large-payload")]
        {
            return super::super::transport_config::with_reply_buffer(|output|{
                // One host-configured buffer per fresh store. Copy only the
                // exact accepted return length into the owned Python string.
                let size=unsafe{stage_call(name.as_ptr() as u32,name.len() as u32,
                    args.as_ptr() as u32,args.len() as u32,output.as_mut_ptr() as u32,output.len() as u32)};
                if size<0||size as usize>output.len(){return Err(vm.new_runtime_error("Host callback refused or failed"));}
                String::from_utf8(output[..size as usize].to_vec()).map_err(|_|vm.new_runtime_error("Invalid host reply encoding"))
            }).ok_or_else(||vm.new_runtime_error("Missing trusted transport configuration"))?;
        }
        #[cfg(not(feature="large-payload"))]
        {
            let mut output = vec![0u8; 65536];
            // Existing v1 route unchanged. All buffers remain live and disjoint
            // during the synchronous import; host independently verifies them.
            let size=unsafe{stage_call(name.as_ptr() as u32,name.len() as u32,
                args.as_ptr() as u32,args.len() as u32,output.as_mut_ptr() as u32,output.len() as u32)};
            if size<0||size as usize>output.len(){return Err(vm.new_runtime_error("Host callback refused or failed"));}
            output.truncate(size as usize);
            String::from_utf8(output).map_err(|_|vm.new_runtime_error("Invalid host reply encoding"))
        }
    }
}

//! Bounded host-owned source buffer. No pointer supplied by the caller is dereferenced.
use super::{USED,run_source};
use std::cell::RefCell;

const MAX_SOURCE:usize=64*1024;
#[cfg(not(feature = "staged-callback"))]
const SCRIPT:&str="import encodings\nfrom _forge_runtime.runner import run\nresult = run(source, 'document://forge/model.py', False)";
#[cfg(feature = "staged-callback")]
const SCRIPT:&str="import encodings\nfrom _forge_runtime.runner import run\nresult = run(source, 'document://forge/model.py', True)";
thread_local!{
    static INPUT:RefCell<Option<Vec<u8>>>=const{RefCell::new(None)};
}

/// Allocate the only source buffer. The host writes exactly length bytes to the
/// returned linear-memory offset. Zero means invalid size or state.
#[unsafe(no_mangle)]
pub extern "C" fn forge_source_prepare(length:u32)->u32{
    if length==0||length as usize>MAX_SOURCE||USED.with(|used|used.get()){return 0;}
    INPUT.with(|slot|{
        let mut slot=slot.borrow_mut();
        if slot.is_some(){return 0;}
        let mut bytes=vec![0;length as usize];
        let ptr=bytes.as_mut_ptr() as u32;
        *slot=Some(bytes);
        ptr
    })
}

/// Consume the input once. No external path, arbitrary pointers or mode flags.
/// The instance must be discarded on every nonzero status or trap.
#[unsafe(no_mangle)]
pub extern "C" fn forge_source_run(seed:u32)->u32{
    if USED.with(|used|used.replace(true)){return 1;}
    let Some(bytes)=INPUT.with(|slot|slot.borrow_mut().take())else{return 2;};
    if seed==0{return 2;}
    let Ok(source)=String::from_utf8(bytes)else{return 2;};
    if source.trim().is_empty(){return 2;}
    run_source(&source,seed,SCRIPT,false)
}

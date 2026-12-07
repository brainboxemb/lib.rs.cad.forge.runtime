//! Bounded host-owned source buffer. No pointer supplied by the caller is dereferenced.
use super::{USED,run_source};
use std::cell::RefCell;

const MAX_SOURCE:usize=64*1024;
#[cfg(not(feature = "staged-callback"))]
const SCRIPT:&str="import encodings\nfrom _forge_runtime.runner import run\nresult = run(source, 'document://forge/model.py', False)";
#[cfg(feature = "staged-callback")]
const SCRIPT:&str="import encodings\nfrom _forge_runtime.runner import run\nresult = run(source, 'document://forge/model.py', True)";
#[derive(Clone,Copy,PartialEq,Eq)]
pub(crate) enum InputKind{
    Source,
    #[cfg(feature="project-source")]
    Project,
}
thread_local!{
    static INPUT:RefCell<Option<(InputKind,Vec<u8>)>>=const{RefCell::new(None)};
}

/// Allocate the only source buffer. The host writes exactly length bytes to the
/// returned linear-memory offset. Zero means invalid size or state.
#[unsafe(no_mangle)]
pub extern "C" fn forge_source_prepare(length:u32)->u32{
    prepare_input(length,MAX_SOURCE,InputKind::Source)
}
pub(crate) fn prepare_input(length:u32,max:usize,kind:InputKind)->u32{
    if length==0||length as usize>max||USED.with(|used|used.get()){return 0;}
    INPUT.with(|slot|{
        let mut slot=slot.borrow_mut();
        if slot.is_some(){return 0;}
        let mut bytes=vec![0;length as usize];
        let ptr=bytes.as_mut_ptr() as u32;
        *slot=Some((kind,bytes));
        ptr
    })
}

/// Consume the input once. No external path, arbitrary pointers or mode flags.
/// The instance must be discarded on every nonzero status or trap.
#[unsafe(no_mangle)]
pub extern "C" fn forge_source_run(seed:u32)->u32{
    let source=match take_source(seed){Ok(source)=>source,Err(status)=>return status};
    if source.trim().is_empty(){return 2;}
    #[cfg(feature="large-payload")]
    if super::transport_config::capacity().is_none(){return 2;}
    run_source(&source,seed,SCRIPT,false)
}

/// Compile to bytecode and discard it. No Python execution, VM or CAD host.
#[cfg(any(not(feature = "staged-callback"),feature="unified-validation"))]
#[unsafe(no_mangle)]
pub extern "C" fn forge_source_check(seed:u32)->u32{
    let source=match take_source(seed){Ok(source)=>source,Err(status)=>return status};
    super::store(super::syntax::check(&source,"document://forge/model.py").to_string(),0)
}

/// Evaluate IR without registering the CAD callback or negotiating transport.
#[cfg(feature="unified-validation")]
#[unsafe(no_mangle)]
pub extern "C" fn forge_source_validate(seed:u32)->u32{
    let source=match take_source(seed){Ok(source)=>source,Err(status)=>return status};
    if source.trim().is_empty(){return 2;}
    super::run_source_with_host(&source,seed,"import encodings\nfrom _forge_runtime.runner import run\nresult = run(source, 'document://forge/model.py', False)",false,false)
}

fn take_source(seed:u32)->Result<String,u32>{
    String::from_utf8(take_input(seed,InputKind::Source)?).map_err(|_|2u32)
}
pub(crate) fn take_input(seed:u32,kind:InputKind)->Result<Vec<u8>,u32>{
    if USED.with(|used|used.replace(true)){return Err(1);}
    let (actual,bytes)=INPUT.with(|slot|slot.borrow_mut().take()).ok_or(2u32)?;
    if seed==0||actual!=kind{return Err(2);}
    Ok(bytes)
}

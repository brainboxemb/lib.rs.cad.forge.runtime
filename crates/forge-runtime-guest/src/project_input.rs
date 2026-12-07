//! Isolated project input candidate; shares VM, memory and one-use input state.
use super::run_source;
#[cfg(any(not(feature="staged-callback"),feature="unified-validation"))]
use super::{store,syntax};
use super::project_source::{ProjectSource,MAX_PROJECT_WIRE_BYTES};
use super::source_input::{prepare_input,take_input,InputKind};
#[cfg(any(not(feature="staged-callback"),feature="unified-validation"))]
use serde_json::{Value,json};

#[cfg(not(feature="staged-callback"))]
const SCRIPT:&str="import encodings\nfrom _forge_runtime.project import run_project\nresult = run_project(source, False)";
#[cfg(feature="staged-callback")]
const SCRIPT:&str="import encodings\nfrom _forge_runtime.project import run_project\nresult = run_project(source, True)";

#[unsafe(no_mangle)]
pub extern "C" fn forge_project_prepare(length:u32)->u32{
    prepare_input(length,MAX_PROJECT_WIRE_BYTES,InputKind::Project)
}
#[unsafe(no_mangle)]
pub extern "C" fn forge_project_run(seed:u32)->u32{
    let bytes=match take_input(seed,InputKind::Project){Ok(b)=>b,Err(status)=>return status};
    #[cfg(feature="large-payload")]
    if super::transport_config::capacity().is_none(){return 2;}
    if ProjectSource::decode(&bytes).is_err(){return 2;}
    let Ok(text)=std::str::from_utf8(&bytes)else{return 2;};
    run_source(text,seed,SCRIPT,false)
}
#[cfg(any(not(feature="staged-callback"),feature="unified-validation"))]
#[unsafe(no_mangle)]
pub extern "C" fn forge_project_check(seed:u32)->u32{
    let bytes=match take_input(seed,InputKind::Project){Ok(b)=>b,Err(status)=>return status};
    let Ok(project)=ProjectSource::decode(&bytes)else{return 2;};
    let entry=syntax::check(project.entry_source(),&format!("document://project/{}",project.entry_path()));
    let mut checked=1;
    let mut unavailable=entry["status"]=="unavailable";
    let mut diagnostics=entry["diagnostics"].as_array().cloned().unwrap_or_default();
    for module in project.modules(){
        if let (Some(path),Some(source))=(module.path(),module.source()){
            checked+=1;
            let result=syntax::check(source,&format!("document://project/{path}"));
            unavailable|=result["status"]=="unavailable";
            diagnostics.extend(result["diagnostics"].as_array().cloned().unwrap_or_default());
        }
    }
    let mut result=json!({"stage":"syntax","ok":diagnostics.is_empty(),"diagnostics":diagnostics,"files_checked":checked});
    if result["ok"]==Value::Bool(false){
        result["status"]=json!(if unavailable{"unavailable"}else{"invalid"});
    }
    store(result.to_string(),0)
}

/// Evaluate project IR without registering the CAD callback.
#[cfg(feature="unified-validation")]
#[unsafe(no_mangle)]
pub extern "C" fn forge_project_validate(seed:u32)->u32{
    let bytes=match take_input(seed,InputKind::Project){Ok(b)=>b,Err(status)=>return status};
    if ProjectSource::decode(&bytes).is_err(){return 2;}
    let Ok(text)=std::str::from_utf8(&bytes)else{return 2;};
    super::run_source_with_host(text,seed,"import encodings\nfrom _forge_runtime.project import run_project\nresult = run_project(source, False)",false,false)
}

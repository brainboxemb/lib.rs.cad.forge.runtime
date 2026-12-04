//! Qualification-only fixture IO, reporting and low-level ABI canaries.
use super::{SourceValidator,MAX_SOURCE,EXPORTS,on_worker};
use crate::{checkpoint,policy::{FUEL,MEMORY,MAX_RESULT,STACK,TIMEOUT,store,watchdog,string}};
use serde_json::{Value,json};
use std::{fs,path::Path,time::Instant};
use wasmtime::{Engine,Module,Instance};

#[doc(hidden)]
pub fn run(module_path:&Path,reference_path:&Path,evidence_path:&Path)->Result<(),String>{
    let mut report=json!({"result":"failed","scope":"host supplied source, compile-only; no CAD",
        "cases":[],"syntax_cases":[],"limits":{"source_bytes":MAX_SOURCE,"result_bytes":MAX_RESULT,"fuel":FUEL,
            "memory_bytes":MEMORY,"timeout_ms":TIMEOUT.as_millis(),"stack_bytes":STACK}});
    let result=qualify(module_path,reference_path,evidence_path,&mut report);
    if let Err(error)=&result{report["error"]=json!(error);}else{report["result"]=json!("passed");}
    checkpoint(evidence_path,&report)?;
    result
}

fn qualify(module_path:&Path,reference_path:&Path,evidence_path:&Path,report:&mut Value)->Result<(),String>{
    let bytes=fs::read(module_path).map_err(string)?;
    let started=Instant::now();
    let mut validator=SourceValidator::from_trusted_wasm(&bytes)?;
    report["host_initialization_ms"]=json!(started.elapsed().as_millis());
    report["imports"]=json!([]);report["exports"]=json!(EXPORTS);
    let refs:Value=serde_json::from_slice(&fs::read(reference_path).map_err(string)?).map_err(string)?;
    let rows=refs["cases"].as_array().ok_or("Missing source inputs")?;
    if rows.len()!=61{return Err("Expected 53 reference models, seven diagnostics/output and capability case".into());}
    let mut baseline=None;
    for row in rows{
        let name=row["name"].as_str().ok_or("Missing case name")?;
        let source=row["source"].as_str().ok_or("Missing case source")?;
        report["current_case"]=json!(name);checkpoint(evidence_path,report)?;
        let observed=validator.evaluate_ir(source).map_err(|e|e.message)?;
        if baseline.is_none(){baseline=Some(observed.result.clone());}
        report["cases"].as_array_mut().unwrap().push(json!({"name":name,"result":observed.result,
            "fuel_used":observed.fuel_used,"milliseconds":observed.milliseconds}));
        println!("Dynamic WASM source completed: {name}");
    }
    let syntax=refs["syntax_cases"].as_array().ok_or("Missing syntax cases")?;
    if syntax.len()!=10{return Err("Expected exact ten syntax-only cases".into());}
    for row in syntax{
        let name=row["name"].as_str().ok_or("Missing syntax case name")?;
        let source=row["source"].as_str().ok_or("Missing syntax source")?;
        report["current_case"]=json!(name);checkpoint(evidence_path,report)?;
        let observed=validator.check_syntax(source).map_err(|e|e.message)?;
        report["syntax_cases"].as_array_mut().unwrap().push(json!({"name":name,"result":observed.result,
            "fuel_used":observed.fuel_used,"milliseconds":observed.milliseconds}));
        println!("Dynamic WASM syntax-only completed: {name}");
    }
    // The public API must deny empty/oversize input before invoking a guest.
    let oversized=" ".repeat(MAX_SOURCE+1);
    for (name,outcome) in [("empty_syntax",validator.check_syntax("")),
        ("oversize_syntax",validator.check_syntax(&oversized)),
        ("empty_ir",validator.evaluate_ir("")),
        ("oversize_ir",validator.evaluate_ir(&oversized))]{
        let error=outcome.expect_err("Public source limit accepted");
        if error.resource.is_some()||error.message!="Invalid source size"{return Err("Wrong source limit denial".into());}
        report["public_api_denials"][name]=json!(true);
    }
    // Preserve the lower-level exact ABI canaries as well.
    on_worker(||input_denials(&validator.engine,&validator.module,report))??;
    let loop_source="from forge import Box\nmodel = Box(1,2,3)\nwhile True:\n    pass\n";
    let err=validator.evaluate_ir(loop_source).err().ok_or("Infinite model completed")?;
    let trap=err.resource.ok_or_else(||format!("Unexpected source resource error: {}",err.message))?;
    report["resource_trap"]=json!(trap);
    let source=rows[0]["source"].as_str().ok_or("Missing recovery source")?;
    let recovered=validator.evaluate_ir(source).map_err(|e|e.message)?.result;
    if Some(recovered)!=baseline{return Err("Fresh-store source recovery changed model".into());}
    report["recovery"]=json!(true);
    report.as_object_mut().unwrap().remove("current_case");
    Ok(())
}

fn input_denials(engine:&Engine,module:&Module,report:&mut Value)->Result<(),String>{
    for (name,input) in [("invalid_utf8",vec![0xff]),("blank",b" \n\t".to_vec())]{
        let mut state=store(engine,FUEL,MEMORY)?;
        watchdog(engine,TIMEOUT,||->Result<(),String>{
            let instance=Instance::new(&mut state,module,&[]).map_err(string)?;
            let prepare=instance.get_typed_func::<u32,u32>(&mut state,"forge_source_prepare").map_err(string)?;
            let run=instance.get_typed_func::<u32,u32>(&mut state,"forge_source_run").map_err(string)?;
            let ptr=prepare.call(&mut state,input.len() as u32).map_err(string)?;
            if ptr==0{return Err("Valid buffer reservation denied".into());}
            instance.get_memory(&mut state,"memory").ok_or("Missing memory")?.write(&mut state,ptr as usize,&input).map_err(string)?;
            if run.call(&mut state,1).map_err(string)?!=2||run.call(&mut state,1).map_err(string)?!=1{
                return Err("Invalid source accepted or reused".into());
            }
            Ok(())
        })?;
        report["input_denials"][name]=json!(true);
    }
    let mut state=store(engine,FUEL,MEMORY)?;
    watchdog(engine,TIMEOUT,||->Result<(),String>{
        let instance=Instance::new(&mut state,module,&[]).map_err(string)?;
        let prepare=instance.get_typed_func::<u32,u32>(&mut state,"forge_source_prepare").map_err(string)?;
        let run=instance.get_typed_func::<u32,u32>(&mut state,"forge_source_run").map_err(string)?;
        for length in [0,MAX_SOURCE as u32+1,u32::MAX]{
            if prepare.call(&mut state,length).map_err(string)?!=0{return Err("Invalid reservation accepted".into());}
        }
        let ptr=prepare.call(&mut state,MAX_SOURCE as u32).map_err(string)? as usize;
        let size=instance.get_memory(&mut state,"memory").ok_or("Missing memory")?.data_size(&state);
        if ptr==0||ptr.checked_add(MAX_SOURCE).is_none_or(|end|end>size){return Err("Maximum source reservation invalid".into());}
        if prepare.call(&mut state,1).map_err(string)?!=0{return Err("Second reservation accepted".into());}
        if run.call(&mut state,0).map_err(string)?!=2||prepare.call(&mut state,1).map_err(string)?!=0{
            return Err("Invalid seed accepted or source rearmed".into());
        }
        Ok(())
    })?;
    report["input_denials"]["reservation_and_seed"]=json!(true);
    Ok(())
}


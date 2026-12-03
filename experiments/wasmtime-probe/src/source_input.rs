//! Reusable zero-import source validation and its exact qualification harness.
use crate::{checkpoint,policy::{FUEL,MEMORY,MAX_RESULT,STACK,TIMEOUT,store,watchdog,string}};
use serde_json::{Value,json};
use std::{fs,path::Path,thread,time::Instant};
use wasmtime::{Config,Engine,ExternType,Instance,Module,Store,StoreLimits,Trap,ValType};

const MAX_SOURCE:usize=65536;
const EXPORTS:[&str;6]=["forge_fixed_result_len","forge_fixed_result_ptr","forge_source_check","forge_source_prepare","forge_source_run","memory"];

/// A failed host boundary or resource limit, distinct from guest diagnostics.
#[derive(Debug)]
pub struct ValidationError { pub message:String, pub resource:Option<&'static str> }

impl ValidationError {
    fn boundary(error:impl std::fmt::Display)->Self{Self{message:error.to_string(),resource:None}}
}
impl std::fmt::Display for ValidationError {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(&self.message)}
}
impl std::error::Error for ValidationError {}

/// The guest result and bounded host metrics. A diagnostic result is not a host failure.
#[derive(Debug)]
pub struct ValidationResult { pub result:Value, pub fuel_used:u64, pub milliseconds:u128 }

/// A reusable, serial validator for one trusted, version-bound guest module.
/// Construct and invoke only from a consumer worker, never the UI owner thread.
/// The host supplies verified build bytes; authored code is only the UTF-8 source.
/// No WASI, filesystem, native interpreter, CAD callback or fallback.
pub struct SourceValidator { engine:Engine, module:Module }

impl SourceValidator {
    pub fn from_trusted_wasm(bytes:&[u8])->Result<Self,String>{
        if bytes.is_empty()||bytes.len()>80*1024*1024{return Err("Guest module size quota".into());}
        on_worker(||{
            let mut config=Config::new();
            config.consume_fuel(true).epoch_interruption(true).max_wasm_stack(STACK)
                .async_stack_size(32*1024*1024).wasm_multi_memory(false).wasm_memory64(false);
            let engine=Engine::new(&config).map_err(string)?;
            let module=Module::new(&engine,bytes).map_err(string)?;
            check_abi(&module)?;
            Ok(Self{engine,module})
        })?
    }

    /// Compile-only Python syntax validation; the guest never runs authored code.
    pub fn check_syntax(&mut self,source:&str)->Result<ValidationResult,ValidationError>{
        self.validate(source,true)
    }

    /// Evaluate the model in the isolated zero-import guest to produce IR or diagnostics.
    /// This does execute authored Python inside the bounded guest, never in CAD.
    pub fn evaluate_ir(&mut self,source:&str)->Result<ValidationResult,ValidationError>{
        self.validate(source,false)
    }

    fn validate(&mut self,source:&str,syntax:bool)->Result<ValidationResult,ValidationError>{
        if source.is_empty()||source.len()>MAX_SOURCE{return Err(ValidationError::boundary("Invalid source size"));}
        // Exclusive mutable access serializes watchdog epochs for this engine.
        // Every call owns a fresh store and instance; neither survives a trap.
        on_worker(||{
            let started=Instant::now();
            let mut state=store(&self.engine,FUEL,MEMORY).map_err(ValidationError::boundary)?;
            let result=watchdog(&self.engine,TIMEOUT,||invoke_entry(&self.module,&mut state,source.as_bytes(),syntax))?;
            Ok(ValidationResult{result,fuel_used:FUEL-state.get_fuel().map_err(ValidationError::boundary)?,
                milliseconds:started.elapsed().as_millis()})
        }).map_err(ValidationError::boundary)?
    }
}

fn on_worker<T:Send>(work:impl FnOnce()->T+Send)->Result<T,String>{
    // Enforce the pinned host stack even with default-stack consumer workers.
    thread::scope(|scope|{
        thread::Builder::new().name("forge-source-validator".into()).stack_size(32*1024*1024)
            .spawn_scoped(scope,work).map_err(string)?.join().map_err(|_|"Source validation worker panicked".into())
    })
}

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
    let mut validator=SourceValidator::from_trusted_wasm(&bytes)?;
    report["imports"]=json!([]);report["exports"]=json!(EXPORTS);
    let refs:Value=serde_json::from_slice(&fs::read(reference_path).map_err(string)?).map_err(string)?;
    let rows=refs["cases"].as_array().ok_or("Missing source inputs")?;
    if rows.len()!=57{return Err("Expected 49 reference models, seven diagnostics/output and capability case".into());}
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

fn invoke_entry(module:&Module,state:&mut Store<StoreLimits>,source:&[u8],syntax:bool)->Result<Value,ValidationError>{
    if source.is_empty()||source.len()>MAX_SOURCE{return Err(ValidationError::boundary("Invalid source size"));}
    let instance=Instance::new(&mut *state,module,&[]).map_err(ValidationError::boundary)?;
    let prepare=instance.get_typed_func::<u32,u32>(&mut *state,"forge_source_prepare").map_err(ValidationError::boundary)?;
    let entry=if syntax{"forge_source_check"}else{"forge_source_run"};
    let other=if syntax{"forge_source_run"}else{"forge_source_check"};
    let run=instance.get_typed_func::<u32,u32>(&mut *state,entry).map_err(ValidationError::boundary)?;
    let alternate=instance.get_typed_func::<u32,u32>(&mut *state,other).map_err(ValidationError::boundary)?;
    let ptr=prepare.call(&mut *state,source.len() as u32).map_err(ValidationError::boundary)? as usize;
    let mem=instance.get_memory(&mut *state,"memory").ok_or_else(||ValidationError::boundary("Missing memory"))?;
    if ptr==0||ptr.checked_add(source.len()).is_none_or(|end|end>mem.data_size(&*state)){
        return Err(ValidationError::boundary("Source range invalid"));
    }
    mem.write(&mut *state,ptr,source).map_err(ValidationError::boundary)?;
    if prepare.call(&mut *state,1).map_err(ValidationError::boundary)?!=0{return Err(ValidationError::boundary("Second reservation accepted"));}
    let mut seed=0;
    while seed==0{let mut b=[0;4];getrandom::fill(&mut b).map_err(ValidationError::boundary)?;seed=u32::from_le_bytes(b);}
    let status=run.call(&mut *state,seed).map_err(|e|{
        let resource=match e.downcast_ref::<Trap>(){
            Some(Trap::OutOfFuel)=>Some("OutOfFuel"),Some(Trap::Interrupt)=>Some("Interrupt"),_=>None,
        };
        ValidationError{message:format!("{e:#}"),resource}
    })?;
    if status!=0{return Err(ValidationError::boundary(format!("Source guest status {status}")));}
    let len=instance.get_typed_func::<(),u32>(&mut *state,"forge_fixed_result_len").map_err(ValidationError::boundary)?
        .call(&mut *state,()).map_err(ValidationError::boundary)? as usize;
    let ptr=instance.get_typed_func::<(),u32>(&mut *state,"forge_fixed_result_ptr").map_err(ValidationError::boundary)?
        .call(&mut *state,()).map_err(ValidationError::boundary)? as usize;
    if len==0||len>MAX_RESULT{return Err(ValidationError::boundary("Source result quota"));}
    let end=ptr.checked_add(len).filter(|end|*end<=mem.data_size(&*state)).ok_or_else(||ValidationError::boundary("Result outside guest memory"))?;
    let value=serde_json::from_slice(&mem.data(&*state)[ptr..end]).map_err(ValidationError::boundary)?;
    if run.call(&mut *state,seed).map_err(ValidationError::boundary)?!=1||alternate.call(&mut *state,seed).map_err(ValidationError::boundary)?!=1||prepare.call(&mut *state,1).map_err(ValidationError::boundary)?!=0{
        return Err(ValidationError::boundary("Source instance reused"));
    }
    Ok(value)
}

fn check_abi(module:&Module)->Result<(),String>{
    if module.imports().next().is_some(){return Err("Unexpected source ABI import".into());}
    let mut names=Vec::new();
    for export in module.exports(){
        let name=export.name();
        let valid=match (name,export.ty()){
            ("memory",ExternType::Memory(mem))=>!mem.is_64()&&!mem.is_shared()&&mem.maximum().is_some_and(|p|p<=4096),
            ("forge_source_prepare"|"forge_source_run"|"forge_source_check",ExternType::Func(f))=>
                f.params().count()==1&&f.params().all(|t|matches!(t,ValType::I32))&&f.results().count()==1&&f.results().all(|t|matches!(t,ValType::I32)),
            ("forge_fixed_result_len"|"forge_fixed_result_ptr",ExternType::Func(f))=>
                f.params().count()==0&&f.results().count()==1&&f.results().all(|t|matches!(t,ValType::I32)),
            _=>false,
        };
        if !valid{return Err(format!("Unexpected source ABI export {name}"));}
        names.push(name.to_owned());
    }
    names.sort();
    if names!=EXPORTS{return Err("Incomplete source ABI".into());}
    Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn rejects_untrusted_abi_shapes(){
        for bytes in [
            b"(module (import \"ambient\" \"forbidden\" (func)))".as_slice(),
            b"(module (memory (export \"memory\") 1 4096))".as_slice(),
            b"(module (memory (export \"memory\") 1 4096) (func (export \"forge_source_check\")))".as_slice(),
        ]{
            assert!(SourceValidator::from_trusted_wasm(bytes).is_err());
        }
        assert!(SourceValidator::from_trusted_wasm(&[]).is_err());
    }
}

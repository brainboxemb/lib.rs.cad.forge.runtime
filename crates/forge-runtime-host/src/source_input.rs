//! Reusable zero-import source validation.
use crate::{policy::{FUEL,MEMORY,MAX_RESULT,STACK,TIMEOUT,store,watchdog,string}};
use serde_json::Value;
use crate::project_source::{ProjectSource,MAX_PROJECT_WIRE_BYTES};
use std::{thread,time::Instant,sync::{Arc,atomic::{AtomicBool,Ordering}}};
use wasmtime::{Config,Engine,ExternType,Instance,Linker,Module,Store,StoreLimits,Trap,ValType};

#[cfg(feature="qualification")]
#[path = "../tests/qualification/source_input.rs"]
mod qualification;
#[cfg(feature="qualification")]
#[doc(hidden)]
pub use qualification::run;

const MAX_SOURCE:usize=65536;
const EXPORTS:[&str;6]=["forge_fixed_result_len","forge_fixed_result_ptr","forge_source_check","forge_source_prepare","forge_source_run","memory"];
const PROJECT_EXPORTS:[&str;9]=["forge_fixed_result_len","forge_fixed_result_ptr","forge_project_check","forge_project_prepare","forge_project_run","forge_source_check","forge_source_prepare","forge_source_run","memory"];

/// A failed host boundary or resource limit, distinct from guest diagnostics.
#[derive(Debug)]
pub struct ValidationError { pub message:String, pub resource:Option<&'static str> }

impl ValidationError {
    pub(crate) fn boundary(error:impl std::fmt::Display)->Self{Self{message:error.to_string(),resource:None}}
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
pub struct SourceValidator { engine:Engine, module:Module, project_abi:bool }

impl SourceValidator {
    pub fn from_trusted_wasm(bytes:&[u8])->Result<Self,String>{
        if bytes.is_empty()||bytes.len()>80*1024*1024{return Err("Guest module size quota".into());}
        on_worker(||{
            let mut config=Config::new();
            config.consume_fuel(true).epoch_interruption(true).max_wasm_stack(STACK)
                .async_stack_size(32*1024*1024).wasm_multi_memory(false).wasm_memory64(false);
            let engine=Engine::new(&config).map_err(string)?;
            let module=Module::new(&engine,bytes).map_err(string)?;
            let project_abi=check_abi(&module)?;
            Ok(Self{engine,module,project_abi})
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

    /// Explicit project-mode validation requires the explicit project validation export inventory.
    pub fn check_project_syntax(&mut self,project:&ProjectSource)->Result<ValidationResult,ValidationError>{
        self.validate_project(project,true)
    }
    pub fn evaluate_project_ir(&mut self,project:&ProjectSource)->Result<ValidationResult,ValidationError>{
        self.validate_project(project,false)
    }
    pub fn supports_project_source(&self)->bool{self.project_abi}
    fn validate_project(&mut self,project:&ProjectSource,syntax:bool)->Result<ValidationResult,ValidationError>{
        if !self.project_abi{return Err(ValidationError::boundary("Guest does not support project input"));}
        self.validate_bytes(&project.encode(),syntax,true)
    }
    fn validate(&mut self,source:&str,syntax:bool)->Result<ValidationResult,ValidationError>{
        self.validate_bytes(source.as_bytes(),syntax,false)
    }
    fn validate_bytes(&mut self,source:&[u8],syntax:bool,project:bool)->Result<ValidationResult,ValidationError>{
        validate_compiled(&self.engine,&self.module,source,syntax,project,self.project_abi,false)
    }
}

/// Both callers hold exclusive mutable ownership of their engine while this runs.
pub(crate) fn validate_compiled(engine:&Engine,module:&Module,source:&[u8],syntax:bool,project:bool,project_abi:bool,unified:bool)->Result<ValidationResult,ValidationError>{
    let max=if project{MAX_PROJECT_WIRE_BYTES}else{MAX_SOURCE};
    if source.is_empty()||source.len()>max{return Err(ValidationError::boundary("Invalid source size"));}
    on_worker(||{
        let started=Instant::now();
        let mut state=store(engine,FUEL,MEMORY).map_err(ValidationError::boundary)?;
        let denied=Arc::new(AtomicBool::new(false));
        let result=watchdog(engine,TIMEOUT,||{
            let instance=if unified{
                // No handler, CAD session or guest memory access exists in this path.
                let mut linker=Linker::new(engine);
                let attempted=denied.clone();
                linker.func_wrap("forge_stage","call",move|_:u32,_:u32,_:u32,_:u32,_:u32,_:u32|->i32{
                    attempted.store(true,Ordering::Relaxed);
                    -1
                }).map_err(ValidationError::boundary)?;
                linker.instantiate(&mut state,module).map_err(ValidationError::boundary)?
            }else{
                Instance::new(&mut state,module,&[]).map_err(ValidationError::boundary)?
            };
            invoke_entry(instance,&mut state,source,syntax,project,project_abi,unified)
        });
        if denied.load(Ordering::Relaxed){return Err(ValidationError::boundary("Validation attempted a forbidden CAD callback"));}
        Ok(ValidationResult{result:result?,fuel_used:FUEL-state.get_fuel().map_err(ValidationError::boundary)?,
            milliseconds:started.elapsed().as_millis()})
    }).map_err(ValidationError::boundary)?
}

fn on_worker<T:Send>(work:impl FnOnce()->T+Send)->Result<T,String>{
    // Enforce the pinned host stack even with default-stack consumer workers.
    thread::scope(|scope|{
        thread::Builder::new().name("forge-source-validator".into()).stack_size(32*1024*1024)
            .spawn_scoped(scope,work).map_err(string)?.join().map_err(|_|"Source validation worker panicked".into())
    })
}

fn invoke_entry(instance:Instance,state:&mut Store<StoreLimits>,source:&[u8],syntax:bool,project:bool,project_abi:bool,unified:bool)->Result<Value,ValidationError>{
    let max=if project{MAX_PROJECT_WIRE_BYTES}else{MAX_SOURCE};
    if source.is_empty()||source.len()>max{return Err(ValidationError::boundary("Invalid source size"));}
    let prepare_name=if project{"forge_project_prepare"}else{"forge_source_prepare"};
    let prepare=instance.get_typed_func::<u32,u32>(&mut *state,prepare_name).map_err(ValidationError::boundary)?;
    let (check,model)=if project{
        ("forge_project_check",if unified{"forge_project_validate"}else{"forge_project_run"})
    }else{
        ("forge_source_check",if unified{"forge_source_validate"}else{"forge_source_run"})
    };
    let (entry,other)=if syntax{(check,model)}else{(model,check)};
    let run=instance.get_typed_func::<u32,u32>(&mut *state,entry).map_err(ValidationError::boundary)?;
    let alternate=instance.get_typed_func::<u32,u32>(&mut *state,other).map_err(ValidationError::boundary)?;
    let ptr=prepare.call(&mut *state,source.len() as u32).map_err(ValidationError::boundary)? as usize;
    let mem=instance.get_memory(&mut *state,"memory").ok_or_else(||ValidationError::boundary("Missing memory"))?;
    if ptr==0||ptr.checked_add(source.len()).is_none_or(|end|end>mem.data_size(&*state)){
        return Err(ValidationError::boundary("Source range invalid"));
    }
    mem.write(&mut *state,ptr,source).map_err(ValidationError::boundary)?;
    if prepare.call(&mut *state,1).map_err(ValidationError::boundary)?!=0{return Err(ValidationError::boundary("Second reservation accepted"));}
    if project_abi{
        let cross=instance.get_typed_func::<u32,u32>(&mut *state,if project{"forge_source_prepare"}else{"forge_project_prepare"}).map_err(ValidationError::boundary)?;
        if cross.call(&mut *state,1).map_err(ValidationError::boundary)?!=0{return Err(ValidationError::boundary("Cross-mode reservation accepted"));}
    }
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
    if project_abi{
        let cross=instance.get_typed_func::<u32,u32>(&mut *state,if project{"forge_source_run"}else{"forge_project_run"}).map_err(ValidationError::boundary)?;
        if cross.call(&mut *state,seed).map_err(ValidationError::boundary)?!=1{return Err(ValidationError::boundary("Cross-mode instance reused"));}
    }
    if unified{
        // All execution and validation modes share one consumed input.
        for name in ["forge_source_run","forge_project_run","forge_source_check","forge_project_check","forge_source_validate","forge_project_validate"]{
            let entry=instance.get_typed_func::<u32,u32>(&mut *state,name).map_err(ValidationError::boundary)?;
            if entry.call(&mut *state,seed).map_err(ValidationError::boundary)?!=1{return Err(ValidationError::boundary("Unified instance reused"));}
        }
    }
    Ok(value)
}

fn check_abi(module:&Module)->Result<bool,String>{
    if module.imports().next().is_some(){return Err("Unexpected source ABI import".into());}
    let mut names=Vec::new();
    for export in module.exports(){
        let name=export.name();
        let valid=match (name,export.ty()){
            ("memory",ExternType::Memory(mem))=>!mem.is_64()&&!mem.is_shared()&&mem.maximum().is_some_and(|p|p<=4096),
            ("forge_source_prepare"|"forge_source_run"|"forge_source_check"|
             "forge_project_prepare"|"forge_project_run"|"forge_project_check",ExternType::Func(f))=>
                f.params().count()==1&&f.params().all(|t|matches!(t,ValType::I32))&&f.results().count()==1&&f.results().all(|t|matches!(t,ValType::I32)),
            ("forge_fixed_result_len"|"forge_fixed_result_ptr",ExternType::Func(f))=>
                f.params().count()==0&&f.results().count()==1&&f.results().all(|t|matches!(t,ValType::I32)),
            _=>false,
        };
        if !valid{return Err(format!("Unexpected source ABI export {name}"));}
        names.push(name.to_owned());
    }
    names.sort();
    if names==EXPORTS{return Ok(false);}
    if names==PROJECT_EXPORTS{return Ok(true);}
    Err("Incomplete source ABI".into())
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn unified_denial_is_sticky_even_if_guest_returns_success(){
        let mut config=Config::new();
        config.consume_fuel(true).epoch_interruption(true);
        let engine=Engine::new(&config).unwrap();
        let base=r#"(module
            (import "forge_stage" "call" (func $call (param i32 i32 i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1 1)
            (data (i32.const 16) "{\22stage\22:\22syntax\22,\22ok\22:true}")
            (global $prepared (mut i32) (i32.const 0))
            (global $used (mut i32) (i32.const 0))
            (func (export "forge_source_prepare") (param i32) (result i32)
              global.get $prepared if (result i32) i32.const 0 else
              i32.const 1 global.set $prepared i32.const 128 end)
            (func (export "forge_project_prepare") (param i32) (result i32) i32.const 0)
            (func (export "forge_source_check") (param i32) (result i32)
              global.get $used if (result i32) i32.const 1 else
              i32.const 1 global.set $used CALLBACK i32.const 0 end)
            (func (export "forge_source_validate") (param i32) (result i32) i32.const 1)
            (func (export "forge_project_validate") (param i32) (result i32) i32.const 1)
            (func (export "forge_project_check") (param i32) (result i32) i32.const 1)
            (func (export "forge_source_run") (param i32) (result i32) i32.const 1)
            (func (export "forge_project_run") (param i32) (result i32) i32.const 1)
            (func (export "forge_fixed_result_len") (result i32) i32.const 28)
            (func (export "forge_fixed_result_ptr") (result i32) i32.const 16))"#;
        let clean=Module::new(&engine,base.replace("CALLBACK","")).unwrap();
        assert_eq!(validate_compiled(&engine,&clean,b"pass",true,false,true,true).unwrap().result["ok"],true);
        let attack=Module::new(&engine,base.replace("CALLBACK","i32.const -1 i32.const -1 i32.const -1 i32.const -1 i32.const -1 i32.const -1 call $call drop")).unwrap();
        let error=validate_compiled(&engine,&attack,b"pass",true,false,true,true).unwrap_err();
        assert!(error.message.contains("forbidden CAD callback"),"{error:?}");
    }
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

//! Shared isolated VM lifecycle and bounded named ABI. No CAD command semantics.
use crate::staged_contract::Failure;
use crate::named_callback::{read_call_with_limits,BoundaryError,INPUT_MAX,OUTPUT_MAX};
use serde_json::Value;
use std::{sync::mpsc,thread,time::Duration};
use wasmtime::{Caller,Config,Engine,ExternType,Linker,Module,Store,StoreLimits,StoreLimitsBuilder,ValType};

pub(crate) const FUEL:u64=10_000_000_000;
pub(crate) const MEMORY:usize=256*1024*1024;
pub(crate) const MAX_RESULT:usize=2*1024*1024;
pub(crate) const TIMEOUT:Duration=Duration::from_secs(15);
pub(crate) const EXPORTS:[&str;4]=["forge_fixed_fixture","forge_fixed_result_len","forge_fixed_result_ptr","memory"];
pub(crate) const MAX_SOURCE:usize=64*1024;
const UNIFIED_EXPORTS:[&str;12]=["forge_fixed_result_len","forge_fixed_result_ptr","forge_project_check","forge_project_prepare","forge_project_run","forge_project_validate","forge_source_check","forge_source_prepare","forge_source_run","forge_source_validate","forge_transport_configure","memory"];
pub(crate) const PROJECT_EXPORTS:[&str;8]=["forge_fixed_result_len","forge_fixed_result_ptr","forge_project_prepare","forge_project_run","forge_source_prepare","forge_source_run","forge_transport_configure","memory"];


pub trait Peer<C>:'static{
    fn call(&mut self,command:C,remaining:Duration)->Result<Vec<u8>,Failure>;
}
/// Numeric guest declarations only; never dereference a rejected buffer for logging.
#[derive(Clone,Copy)]
pub(crate) struct DeclaredCall {
    pub name_bytes:u32,
    pub request_bytes:u32,
    pub reply_capacity_bytes:u32,
    pub request_limit_bytes:u32,
}
// Internal only: public entry points select a reviewed policy, not guest code.
pub(crate) trait Transaction:'static{
    type Command;
    fn failure(&self)->Option<Failure>;
    fn begin(&mut self,name:&str,raw:&[u8])->Result<(Self::Command,Duration),Failure>;
    fn complete(&mut self,raw:Result<&[u8],Failure>)->Result<(),Failure>;
    fn engine_finished(&mut self,successful:bool)->Result<(),Failure>;
    fn abort(&mut self,reason:Failure);
    fn request_limit(&self)->u32{INPUT_MAX}
    fn reply_limit(&self)->u32{OUTPUT_MAX}
    fn attempt(&mut self,_declared:DeclaredCall){}
    fn reject(&mut self,reason:Failure,_category:&'static str){self.abort(reason)}
    fn blocked(&mut self){}
    fn delivered(&mut self,_bytes:usize){}
    fn phase(&mut self,_name:&'static str){}
    fn timeout(&self)->Duration{TIMEOUT}
}


/// Experimental host-owned transaction state; not a guest-visible API.
pub struct State<P,T>{
    pub policy:T,
    pub peer:P,
    pub limits:StoreLimits,
    pub peer_calls:usize,
    pub attempts:usize,
    pub delivered:usize,
}
impl<P,T> State<P,T>{
    pub fn new(policy:T,peer:P,limits:StoreLimits)->Self{
        Self{policy,peer,limits,peer_calls:0,attempts:0,delivered:0}
    }
}


pub(crate) fn mediate<P,T>(mut caller:Caller<'_,State<P,T>>,name:u32,name_len:u32,ptr:u32,len:u32,out:u32,cap:u32)->i32
where T:Transaction,P:Peer<T::Command>{
    let state=caller.data_mut();
    state.attempts=state.attempts.saturating_add(1);
    let limit=state.policy.request_limit();
    let reply_limit=state.policy.reply_limit();
    state.policy.attempt(DeclaredCall{name_bytes:name_len,request_bytes:len,reply_capacity_bytes:cap,request_limit_bytes:limit});
    if state.policy.failure().is_some(){state.policy.blocked();return -1;}
    let Some(mem)=caller.get_export("memory").and_then(|e|e.into_memory())else{return deny(&mut caller,Failure::Policy,"missing_memory");};
    let (name,bytes,output)=match read_call_with_limits(mem.data(&caller),name,name_len,ptr,len,out,cap,limit,reply_limit){
        Ok(request)=>(request.name.to_owned(),request.args.to_vec(),request.output),
        Err(BoundaryError::Quota)=>return deny(&mut caller,Failure::Quota,"boundary_quota"),
        Err(BoundaryError::Range)=>return deny(&mut caller,Failure::Policy,"boundary_range"),
        Err(BoundaryError::Name)=>return deny(&mut caller,Failure::Policy,"boundary_name"),
    };
    // The boundary admits an envelope. The trusted peer owns authorization.
    let Ok((command,remaining))=caller.data_mut().policy.begin(&name,&bytes)else{return -1;};
    let state=caller.data_mut();
    state.peer_calls+=1;
    let reply=match state.peer.call(command,remaining){
        Ok(value)=>value,
        Err(reason)=>{let _=state.policy.complete(Err(reason));return -1;}
    };
    if reply.len()>cap as usize||reply.len()>reply_limit as usize{
        return deny(&mut caller,Failure::Quota,"reply_capacity");
    }
    if state.policy.complete(Ok(&reply)).is_err(){return -1;}
    if mem.write(&mut caller,output.start,&reply).is_err(){return deny(&mut caller,Failure::Host,"reply_write");}
    caller.data_mut().delivered+=1;
    caller.data_mut().policy.delivered(reply.len());
    reply.len() as i32
}


pub fn check_import(module:&Module)->Result<(),String>{
    let imports:Vec<_>=module.imports().collect();
    if imports.len()!=1||imports[0].module()!="forge_stage"||imports[0].name()!="call"{
        return Err("Unexpected import inventory".into());
    }
    let ExternType::Func(ty)=imports[0].ty()else{return Err("Unexpected import type".into());};
    if ty.params().count()!=6||!ty.params().all(|t|matches!(t,ValType::I32))
        ||ty.results().count()!=1||!ty.results().all(|t|matches!(t,ValType::I32)){
        return Err("Unexpected callback signature".into());
    }
    Ok(())
}


#[derive(Clone,Copy,PartialEq,Eq)]
enum GuestMode{Fixed,Project,Unified}
impl GuestMode{
    fn transport(self)->bool{self!=Self::Fixed}
    fn source(self)->bool{self!=Self::Fixed}
}
pub(crate) struct PythonHost{engine:Engine,module:Module,mode:GuestMode}
#[derive(Clone,Copy)]
pub(crate) enum Input<'a>{Fixed(u32),Source(&'a [u8]),Project(&'a [u8])}
pub struct Execution<P,T>{
    pub guest:Result<Value,String>,
    pub state:State<P,T>,
    pub fuel_used:u64,
    pub trap:Option<wasmtime::Trap>,
    pub partial_guest:Option<Value>,
    pub memory_bytes:Option<usize>,
}
impl PythonHost{
    pub(crate) fn new_fixed(bytes:&[u8])->Result<Self,String>{
        Self::new_with_mode(bytes,GuestMode::Fixed)
    }
    pub(crate) fn new_project(bytes:&[u8])->Result<Self,String>{
        Self::new_with_mode(bytes,GuestMode::Project)
    }
    pub(crate) fn new_unified(bytes:&[u8])->Result<Self,String>{
        Self::new_with_mode(bytes,GuestMode::Unified)
    }
    pub(crate) fn validate(&mut self,source:&[u8],syntax:bool,project:bool)->Result<crate::ValidationResult,crate::ValidationError>{
        if self.mode!=GuestMode::Unified{return Err(crate::ValidationError::boundary("Validation requires unified ABI 4"));}
        crate::source_input::validate_compiled(&self.engine,&self.module,source,syntax,project,true,true)
    }
    fn new_with_mode(bytes:&[u8],mode:GuestMode)->Result<Self,String>{
        if bytes.len()>80*1024*1024{return Err("Fixed module exceeds build bound".into());}
        let mut cfg=Config::new();
        cfg.consume_fuel(true).epoch_interruption(true).max_wasm_stack(16*1024*1024)
            .async_stack_size(32*1024*1024).wasm_multi_memory(false).wasm_memory64(false);
        let engine=Engine::new(&cfg).map_err(string)?;
        let module=Module::new(&engine,bytes).map_err(string)?;
        check_import(&module)?;
        let mut names=Vec::new();
        for export in module.exports(){
            let name=export.name();
            let valid=match (name,export.ty()){
                ("memory",ExternType::Memory(mem))=>!mem.is_64()&&!mem.is_shared()&&mem.maximum().is_some_and(|p|p<=4096),
                ("forge_fixed_fixture",ExternType::Func(f)) if !mode.source()=>signature(&f,2),
                ("forge_source_prepare"|"forge_source_run",ExternType::Func(f)) if mode.source()=>signature(&f,1),
                ("forge_transport_configure",ExternType::Func(f)) if mode.transport()=>signature(&f,1),
                ("forge_project_prepare"|"forge_project_run",ExternType::Func(f)) if mode.transport()=>signature(&f,1),
                ("forge_source_check"|"forge_source_validate"|"forge_project_check"|"forge_project_validate",ExternType::Func(f)) if mode==GuestMode::Unified=>signature(&f,1),
                ("forge_fixed_result_len"|"forge_fixed_result_ptr",ExternType::Func(f))=>signature(&f,0),
                _=>false,
            };
            if !valid{return Err(format!("Unexpected fixed Python export {name}"));}
            names.push(name.to_owned());
        }
        names.sort();
        let expected:&[&str]=match mode{GuestMode::Fixed=>&EXPORTS,GuestMode::Project=>&PROJECT_EXPORTS,GuestMode::Unified=>&UNIFIED_EXPORTS};
        if names!=expected{return Err("Incomplete Python export inventory".into());}
        Ok(Self{engine,module,mode})
    }

    /// Execute a fresh guest. This records the actual engine outcome on the
    /// existing policy, not an expected test flag or guest authorization.
    /// The caller still must save/reopen independently and authorize the exact
    /// current binding before publication; failure never permits publication.
    pub(crate) fn run<P,T>(&mut self,input:Input<'_>,policy:T,peer:P)->Result<Execution<P,T>,String>
    where T:Transaction,P:Peer<T::Command>{
        let mut linker=Linker::new(&self.engine);
        linker.func_wrap("forge_stage","call",mediate::<P,T>).map_err(string)?;
        let mut store=Store::new(&self.engine,State::new(policy,peer,
            StoreLimitsBuilder::new().memory_size(MEMORY).table_elements(10000)
                .instances(1).tables(1).memories(1).trap_on_grow_failure(true).build()));
        store.limiter(|s|&mut s.limits);
        store.set_fuel(FUEL).map_err(string)?;
        store.set_epoch_deadline(1);
        store.epoch_deadline_trap();
        let timeout=store.data().policy.timeout();
        let mut trap_kind=None;
        let mut partial_guest=None;
        let mut memory_bytes=None;
        let guest=watchdog(&self.engine,timeout,||->Result<Value,String>{
            store.data_mut().policy.phase("guest.instantiate");
            let instance=linker.instantiate(&mut store,&self.module).map_err(string)?;
            if self.mode.transport(){
                let configure=instance.get_typed_func::<u32,u32>(&mut store,"forge_transport_configure").map_err(string)?;
                let cap=store.data().policy.reply_limit();
                if configure.call(&mut store,cap).map_err(string)?!=0||configure.call(&mut store,cap).map_err(string)?!=1{
                    return Err("Guest transport configuration failed or accepted reuse".into());
                }
            }
            let ptr=instance.get_typed_func::<(),u32>(&mut store,"forge_fixed_result_ptr").map_err(string)?;
            let len=instance.get_typed_func::<(),u32>(&mut store,"forge_fixed_result_len").map_err(string)?;
            let mut seed=0;
            while seed==0{let mut b=[0;4];getrandom::fill(&mut b).map_err(string)?;seed=u32::from_le_bytes(b);}
            let mut trap=|e:wasmtime::Error|{
                trap_kind=e.downcast_ref::<wasmtime::Trap>().cloned();
                format!("{e:#}; typed trap={trap_kind:?}")
            };
            store.data_mut().policy.phase("guest.execute");
            let status=match input{
                Input::Fixed(index)=>{
                    let call=instance.get_typed_func::<(u32,u32),u32>(&mut store,"forge_fixed_fixture").map_err(string)?;
                    call.call(&mut store,(index,seed)).map_err(&mut trap)?
                },
                Input::Source(source)|Input::Project(source)=>{
                    let project=matches!(input,Input::Project(_));
                    if project && !self.mode.transport(){return Err("Project execution requires ABI 3".into());}
                    let (prepare_name,run_name)=if project{("forge_project_prepare","forge_project_run")}else{("forge_source_prepare","forge_source_run")};
                    let prepare=instance.get_typed_func::<u32,u32>(&mut store,prepare_name).map_err(string)?;
                    let call=instance.get_typed_func::<u32,u32>(&mut store,run_name).map_err(string)?;
                    let offset=prepare.call(&mut store,source.len() as u32).map_err(string)? as usize;
                    let mem=instance.get_memory(&mut store,"memory").ok_or("Missing source memory")?;
                    if offset==0||offset.checked_add(source.len()).is_none_or(|end|end>mem.data_size(&store)){
                        return Err("Source reservation outside memory".into());
                    }
                    mem.write(&mut store,offset,source).map_err(string)?;
                    if prepare.call(&mut store,1).map_err(string)?!=0{return Err("Second source reservation accepted".into());}
                    call.call(&mut store,seed).map_err(&mut trap)?
                },
            };
            store.data_mut().policy.phase("guest.result");
            let pointer=ptr.call(&mut store,()).map_err(string)? as usize;
            let length=len.call(&mut store,()).map_err(string)? as usize;
            let mem=instance.get_memory(&mut store,"memory").ok_or("Missing memory")?;
            memory_bytes=Some(mem.data_size(&store));
            if length>MAX_RESULT{return Err("Result quota exceeded".into());}
            let end=pointer.checked_add(length).filter(|end|*end<=mem.data_size(&store)).ok_or("Invalid result range")?;
            let result:Value=serde_json::from_slice(&mem.data(&store)[pointer..end]).map_err(string)?;
            if status!=0{
                let error=format!("Guest status {status}: {result}");
                partial_guest=Some(result);
                return Err(error);
            }
            match input{
                Input::Fixed(index)=>{
                    let call=instance.get_typed_func::<(u32,u32),u32>(&mut store,"forge_fixed_fixture").map_err(string)?;
                    if call.call(&mut store,(index,seed)).map_err(string)?!=1{return Err("Guest accepted reuse".into());}
                },
                Input::Source(_)|Input::Project(_)=>{
                    let project=matches!(input,Input::Project(_));
                    let (prepare_name,run_name)=if project{("forge_project_prepare","forge_project_run")}else{("forge_source_prepare","forge_source_run")};
                    let call=instance.get_typed_func::<u32,u32>(&mut store,run_name).map_err(string)?;
                    let prepare=instance.get_typed_func::<u32,u32>(&mut store,prepare_name).map_err(string)?;
                    if call.call(&mut store,seed).map_err(string)?!=1||prepare.call(&mut store,1).map_err(string)?!=0{
                        return Err("Guest accepted source reuse".into());
                    }
                    if self.mode==GuestMode::Unified{
                        for name in ["forge_source_check","forge_project_check","forge_source_validate","forge_project_validate"]{
                            let entry=instance.get_typed_func::<u32,u32>(&mut store,name).map_err(string)?;
                            if entry.call(&mut store,seed).map_err(string)?!=1{return Err("Guest accepted cross-mode reuse".into());}
                        }
                    }
                },
            }
            Ok(result)
        });
        let fuel_used=FUEL-store.get_fuel().map_err(string)?;
        let mut state=store.into_data();
        let success=guest.as_ref().is_ok_and(|value|value["ok"]==true);
        let _=state.policy.engine_finished(success);
        Ok(Execution{guest,state,fuel_used,trap:trap_kind,partial_guest,memory_bytes})
    }
}

fn signature(ty:&wasmtime::FuncType,params:usize)->bool{
    ty.params().count()==params&&ty.params().all(|v|matches!(v,ValType::I32))
        &&ty.results().count()==1&&ty.results().all(|v|matches!(v,ValType::I32))
}

fn deny<P,T:Transaction>(caller:&mut Caller<'_,State<P,T>>,reason:Failure,category:&'static str)->i32{
    caller.data_mut().policy.reject(reason,category);
    -1
}

fn watchdog<T>(engine:&Engine,timeout:Duration,work:impl FnOnce()->T)->T{
    let (done,receiver)=mpsc::channel::<()>();
    let tick=engine.clone();
    let watcher=thread::spawn(move||{
        if matches!(receiver.recv_timeout(timeout),Err(mpsc::RecvTimeoutError::Timeout)){tick.increment_epoch();}
    });
    let result=work();
    let _=done.send(());
    watcher.join().expect("watchdog thread failed");
    result
}
fn string(e:impl std::fmt::Display)->String{e.to_string()}

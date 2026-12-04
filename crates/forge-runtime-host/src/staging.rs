//! Checked WASM-to-CAD callback boundary. The consumer owns staging and actual CAD I/O.
use crate::staged_box::{BoxTransaction,DesktopBinding,StageCommand};
use crate::staged_contract::Failure;
use crate::named_policy::{NamedCommand,NamedTransaction,BackendIdentity};
use serde_json::Value;
use std::{sync::mpsc,thread,time::Duration};
use crate::named_callback::{read_call,BoundaryError};
pub use crate::named_callback::{INPUT_MAX,OUTPUT_MAX};
use wasmtime::{Caller,Config,Engine,ExternType,Linker,Module,Store,StoreLimits,StoreLimitsBuilder,ValType};

const FUEL:u64=10_000_000_000;
const MEMORY:usize=256*1024*1024;
const MAX_RESULT:usize=2*1024*1024;
const TIMEOUT:Duration=Duration::from_secs(15);
const EXPORTS:[&str;4]=["forge_fixed_fixture","forge_fixed_result_len","forge_fixed_result_ptr","memory"];
const SOURCE_EXPORTS:[&str;5]=["forge_fixed_result_len","forge_fixed_result_ptr","forge_source_prepare","forge_source_run","memory"];
const MAX_SOURCE:usize=64*1024;

/// A trusted adapter receives only a policy-approved command. It must enforce
/// the supplied end-to-end deadline (including host transport) and discard its
/// staging transaction on any failure. A WASM epoch cannot interrupt a blocking
/// native callback. Named commands are authorized before dispatch; no guest
/// filesystem path or document ID is granted by the experimental policies.
pub trait StagePeer<C=StageCommand>:'static{
    fn call(&mut self,command:C,remaining:Duration)->Result<Vec<u8>,Failure>;
}

/// Experimental named peer: trusted owner supplies its checked backend identity.
/// No ambient document access or publication is authorized by this interface.
pub trait NamedPeer:StagePeer<NamedCommand>{
    fn backend_identity(&self)->BackendIdentity;
}

// Internal only: public entry points select a reviewed policy, not guest code.
trait Transaction:'static{
    type Command;
    fn failure(&self)->Option<Failure>;
    fn begin(&mut self,name:&str,raw:&[u8])->Result<(Self::Command,Duration),Failure>;
    fn complete(&mut self,raw:Result<&[u8],Failure>)->Result<(),Failure>;
    fn engine_finished(&mut self,successful:bool)->Result<(),Failure>;
    fn abort(&mut self,reason:Failure);
}

impl Transaction for BoxTransaction{
    type Command=StageCommand;
    fn failure(&self)->Option<Failure>{self.failure()}
    fn begin(&mut self,name:&str,raw:&[u8])->Result<(StageCommand,Duration),Failure>{self.begin(name,raw)}
    fn complete(&mut self,raw:Result<&[u8],Failure>)->Result<(),Failure>{self.complete(raw)}
    fn engine_finished(&mut self,successful:bool)->Result<(),Failure>{self.engine_finished(successful)}
    fn abort(&mut self,reason:Failure){self.abort(reason)}
}

impl Transaction for NamedTransaction{
    type Command=NamedCommand;
    fn failure(&self)->Option<Failure>{self.failure()}
    fn begin(&mut self,name:&str,raw:&[u8])->Result<(NamedCommand,Duration),Failure>{self.begin(name,raw)}
    fn complete(&mut self,raw:Result<&[u8],Failure>)->Result<(),Failure>{self.complete(raw)}
    fn engine_finished(&mut self,successful:bool)->Result<(),Failure>{self.engine_finished(successful)}
    fn abort(&mut self,reason:Failure){self.abort(reason)}
}

/// Experimental host-owned transaction state; not a guest-visible API.
pub struct State<P,T=BoxTransaction>{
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

/// Common checked callback used by the actual WAT and RustPython gates.
pub fn callback<P:StagePeer>(caller:Caller<'_,State<P>>,name:u32,name_len:u32,ptr:u32,len:u32,out:u32,cap:u32)->i32{
    mediate::<P,BoxTransaction>(caller,name,name_len,ptr,len,out,cap)
}

fn mediate<P,T>(mut caller:Caller<'_,State<P,T>>,name:u32,name_len:u32,ptr:u32,len:u32,out:u32,cap:u32)->i32
where T:Transaction,P:StagePeer<T::Command>{
    caller.data_mut().attempts+=1;
    if caller.data().policy.failure().is_some(){return -1;}
    let Some(mem)=caller.get_export("memory").and_then(|e|e.into_memory())else{return deny(&mut caller,Failure::Policy);};
    let (name,bytes,output)=match read_call(mem.data(&caller),name,name_len,ptr,len,out,cap){
        Ok(request)=>(request.name.to_owned(),request.args.to_vec(),request.output),
        Err(BoundaryError::Quota)=>return deny(&mut caller,Failure::Quota),
        Err(_)=>return deny(&mut caller,Failure::Policy),
    };
    // Only the existing host policy interprets the operation and its schema.
    let Ok((command,remaining))=caller.data_mut().policy.begin(&name,&bytes)else{return -1;};
    let state=caller.data_mut();
    state.peer_calls+=1;
    let reply=match state.peer.call(command,remaining){
        Ok(value)=>value,
        Err(reason)=>{let _=state.policy.complete(Err(reason));return -1;}
    };
    if reply.len()>cap as usize||reply.len()>OUTPUT_MAX as usize{
        return deny(&mut caller,Failure::Quota);
    }
    if state.policy.complete(Ok(&reply)).is_err(){return -1;}
    if mem.write(&mut caller,output.start,&reply).is_err(){return deny(&mut caller,Failure::Host);}
    caller.data_mut().delivered+=1;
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

/// Reusable fixed guest host. The owner executes on the qualified 32 MiB native
/// worker stack. One &mut run at a time prevents overlapping epoch watchdogs.
pub struct FixedPythonHost(PythonHost);
/// Source-backed variant of the same checked host, not another VM or adapter.
pub struct SourcePythonHost(PythonHost);
struct PythonHost{engine:Engine,module:Module}
#[derive(Clone,Copy)]
enum Input<'a>{Fixed(u32),Source(&'a [u8])}

pub struct FixedRun<P,T=BoxTransaction>{
    pub guest:Result<Value,String>,
    pub state:State<P,T>,
    pub fuel_used:u64,
}

impl FixedPythonHost{
    pub fn new(bytes:&[u8])->Result<Self,String>{Ok(Self(PythonHost::new(bytes,false)?))}
    pub fn exports(&self)->&[&str]{&EXPORTS}
    pub fn run<P:StagePeer>(&mut self,index:u32,binding:DesktopBinding,peer:P)->Result<FixedRun<P>,String>{
        self.0.run(Input::Fixed(index),BoxTransaction::new(binding),peer)
    }
}
impl SourcePythonHost{
    pub fn new(bytes:&[u8])->Result<Self,String>{Ok(Self(PythonHost::new(bytes,true)?))}
    pub fn exports(&self)->&[&str]{&SOURCE_EXPORTS}
    pub fn run<P:StagePeer>(&mut self,source:&[u8],binding:DesktopBinding,peer:P)->Result<FixedRun<P>,String>{
        self.run_source(source,BoxTransaction::new(binding),peer)
    }

    /// Explicit experimental capability. The resulting transaction cannot publish.
    pub fn run_with_length_parameters<P:StagePeer>(&mut self,source:&[u8],binding:DesktopBinding,peer:P)->Result<FixedRun<P>,String>{
        self.run_source(source,BoxTransaction::with_length_parameters(binding),peer)
    }

    /// Explicit experimental top-hole capability. No publication.
    pub fn run_with_top_holes<P:StagePeer>(&mut self,source:&[u8],binding:DesktopBinding,peer:P)->Result<FixedRun<P>,String>{
        self.run_source(source,BoxTransaction::with_top_holes(binding),peer)
    }

    /// Same guest, limits and callback transport; explicit experimental named policy.
    /// A successful result grants no publication authority.
    pub fn run_named<P:NamedPeer>(&mut self,source:&[u8],peer:P)->Result<FixedRun<P,NamedTransaction>,String>{
        let policy=NamedTransaction::new(peer.backend_identity()).map_err(|e|format!("Backend identity rejected: {e:?}"))?;
        self.run_source(source,policy,peer)
    }

    fn run_source<P,T>(&mut self,source:&[u8],policy:T,peer:P)->Result<FixedRun<P,T>,String>
    where T:Transaction,P:StagePeer<T::Command>{
        if source.is_empty()||source.len()>MAX_SOURCE||
            std::str::from_utf8(source).map_or(true,|s|s.trim().is_empty()){
            return Err("Invalid model source".into());
        }
        self.0.run(Input::Source(source),policy,peer)
    }
}
impl PythonHost{
    fn new(bytes:&[u8],source_input:bool)->Result<Self,String>{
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
                ("forge_fixed_fixture",ExternType::Func(f)) if !source_input=>signature(&f,2),
                ("forge_source_prepare"|"forge_source_run",ExternType::Func(f)) if source_input=>signature(&f,1),
                ("forge_fixed_result_len"|"forge_fixed_result_ptr",ExternType::Func(f))=>signature(&f,0),
                _=>false,
            };
            if !valid{return Err(format!("Unexpected fixed Python export {name}"));}
            names.push(name.to_owned());
        }
        names.sort();
        let expected:&[&str]=if source_input{&SOURCE_EXPORTS}else{&EXPORTS};
        if names!=expected{return Err("Incomplete Python export inventory".into());}
        Ok(Self{engine,module})
    }

    /// Execute a fresh guest. This records the actual engine outcome on the
    /// existing policy, not an expected test flag or guest authorization.
    /// The caller still must save/reopen independently and authorize the exact
    /// current binding before publication; failure never permits publication.
    fn run<P,T>(&mut self,input:Input<'_>,policy:T,peer:P)->Result<FixedRun<P,T>,String>
    where T:Transaction,P:StagePeer<T::Command>{
        let mut linker=Linker::new(&self.engine);
        linker.func_wrap("forge_stage","call",mediate::<P,T>).map_err(string)?;
        let mut store=Store::new(&self.engine,State::new(policy,peer,
            StoreLimitsBuilder::new().memory_size(MEMORY).table_elements(10000)
                .instances(1).tables(1).memories(1).trap_on_grow_failure(true).build()));
        store.limiter(|s|&mut s.limits);
        store.set_fuel(FUEL).map_err(string)?;
        store.set_epoch_deadline(1);
        store.epoch_deadline_trap();
        let guest=watchdog(&self.engine,||->Result<Value,String>{
            let instance=linker.instantiate(&mut store,&self.module).map_err(string)?;
            let ptr=instance.get_typed_func::<(),u32>(&mut store,"forge_fixed_result_ptr").map_err(string)?;
            let len=instance.get_typed_func::<(),u32>(&mut store,"forge_fixed_result_len").map_err(string)?;
            let mut seed=0;
            while seed==0{let mut b=[0;4];getrandom::fill(&mut b).map_err(string)?;seed=u32::from_le_bytes(b);}
            let trap=|e:wasmtime::Error|format!("{e:#}; typed trap={:?}",e.downcast_ref::<wasmtime::Trap>());
            let status=match input{
                Input::Fixed(index)=>{
                    let call=instance.get_typed_func::<(u32,u32),u32>(&mut store,"forge_fixed_fixture").map_err(string)?;
                    call.call(&mut store,(index,seed)).map_err(trap)?
                },
                Input::Source(source)=>{
                    let prepare=instance.get_typed_func::<u32,u32>(&mut store,"forge_source_prepare").map_err(string)?;
                    let call=instance.get_typed_func::<u32,u32>(&mut store,"forge_source_run").map_err(string)?;
                    let offset=prepare.call(&mut store,source.len() as u32).map_err(string)? as usize;
                    let mem=instance.get_memory(&mut store,"memory").ok_or("Missing source memory")?;
                    if offset==0||offset.checked_add(source.len()).is_none_or(|end|end>mem.data_size(&store)){
                        return Err("Source reservation outside memory".into());
                    }
                    mem.write(&mut store,offset,source).map_err(string)?;
                    if prepare.call(&mut store,1).map_err(string)?!=0{return Err("Second source reservation accepted".into());}
                    call.call(&mut store,seed).map_err(trap)?
                },
            };
            let pointer=ptr.call(&mut store,()).map_err(string)? as usize;
            let length=len.call(&mut store,()).map_err(string)? as usize;
            let mem=instance.get_memory(&mut store,"memory").ok_or("Missing memory")?;
            if length>MAX_RESULT{return Err("Result quota exceeded".into());}
            let end=pointer.checked_add(length).filter(|end|*end<=mem.data_size(&store)).ok_or("Invalid result range")?;
            let result:Value=serde_json::from_slice(&mem.data(&store)[pointer..end]).map_err(string)?;
            if status!=0{return Err(format!("Guest status {status}: {result}"));}
            match input{
                Input::Fixed(index)=>{
                    let call=instance.get_typed_func::<(u32,u32),u32>(&mut store,"forge_fixed_fixture").map_err(string)?;
                    if call.call(&mut store,(index,seed)).map_err(string)?!=1{return Err("Guest accepted reuse".into());}
                },
                Input::Source(_)=>{
                    let call=instance.get_typed_func::<u32,u32>(&mut store,"forge_source_run").map_err(string)?;
                    let prepare=instance.get_typed_func::<u32,u32>(&mut store,"forge_source_prepare").map_err(string)?;
                    if call.call(&mut store,seed).map_err(string)?!=1||prepare.call(&mut store,1).map_err(string)?!=0{
                        return Err("Guest accepted source reuse".into());
                    }
                },
            }
            Ok(result)
        });
        let fuel_used=FUEL-store.get_fuel().map_err(string)?;
        let mut state=store.into_data();
        let success=guest.as_ref().is_ok_and(|value|value["ok"]==true);
        let _=state.policy.engine_finished(success);
        Ok(FixedRun{guest,state,fuel_used})
    }
}

fn signature(ty:&wasmtime::FuncType,params:usize)->bool{
    ty.params().count()==params&&ty.params().all(|v|matches!(v,ValType::I32))
        &&ty.results().count()==1&&ty.results().all(|v|matches!(v,ValType::I32))
}

fn deny<P,T:Transaction>(caller:&mut Caller<'_,State<P,T>>,reason:Failure)->i32{
    caller.data_mut().policy.abort(reason);
    -1
}

fn watchdog<T>(engine:&Engine,work:impl FnOnce()->T)->T{
    let (done,receiver)=mpsc::channel::<()>();
    let tick=engine.clone();
    let watcher=thread::spawn(move||{
        if matches!(receiver.recv_timeout(TIMEOUT),Err(mpsc::RecvTimeoutError::Timeout)){tick.increment_epoch();}
    });
    let result=work();
    let _=done.send(());
    watcher.join().expect("watchdog thread failed");
    result
}
fn string(e:impl std::fmt::Display)->String{e.to_string()}

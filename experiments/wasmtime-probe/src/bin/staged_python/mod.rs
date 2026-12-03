//! Fixed Python fixture harness, sharing the actual checked WAT callback.
use super::{State,binding,reopened,callback,check_import,string};
use super::staged_box::{BoxTransaction,Failure};
use serde_json::{Value,json};
use std::{fs,path::Path,sync::mpsc,thread,time::{Duration,Instant}};
use wasmtime::{Config,Engine,ExternType,Linker,Module,Store,StoreLimitsBuilder};

const FUEL:u64=10_000_000_000;
const MEMORY:usize=256*1024*1024;
const MAX_RESULT:usize=2*1024*1024;
const TIMEOUT:Duration=Duration::from_secs(15);

// name, callback attempts, admitted peer calls, delivered replies, fatal reason,
// expected Python ok, expected catch count, simulated host failure
const CASES:&[(&str,usize,usize,usize,Option<Failure>,bool,Option<u64>,bool)]=&[
    ("forge-box",2,2,2,None,true,None,false),
    ("forge-host-failure",1,1,0,Some(Failure::Host),false,None,true),
    ("caught-unknown",1,0,0,Some(Failure::Policy),true,Some(1),false),
    ("caught-duplicate",1,0,0,Some(Failure::Policy),true,Some(1),false),
    ("caught-excess",3,2,2,Some(Failure::Quota),true,Some(1),false),
    ("caught-denial-retry",2,0,0,Some(Failure::Policy),true,Some(2),false),
    ("forged-success",0,0,0,Some(Failure::Sequence),true,None,false),
    ("syntax-error",0,0,0,Some(Failure::Guest),false,None,false),
    ("fresh-recovery",2,2,2,None,true,None,false),
];

pub(super) fn qualify(path:&Path,report:&mut Value)->Result<(),String>{
    let mut cfg=Config::new();
    cfg.consume_fuel(true).epoch_interruption(true).max_wasm_stack(16*1024*1024)
        .async_stack_size(32*1024*1024).wasm_multi_memory(false).wasm_memory64(false);
    let engine=Engine::new(&cfg).map_err(string)?;
    let bytes=fs::read(path).map_err(string)?;
    if bytes.len()>80*1024*1024{return Err("Fixed module exceeds build bound".into());}
    let started=Instant::now();
    let module=Module::new(&engine,&bytes).map_err(string)?;
    check_import(&module)?;
    let mut exports=Vec::new();
    for export in module.exports(){
        let valid=match (export.name(),export.ty()){
            ("memory",ExternType::Memory(mem))=>!mem.is_64()&&!mem.is_shared()&&mem.maximum().is_some_and(|p|p<=4096),
            ("forge_fixed_fixture"|"forge_fixed_result_len"|"forge_fixed_result_ptr",ExternType::Func(_))=>true,
            _=>false,
        };
        if !valid{return Err(format!("Unexpected fixed Python export {}",export.name()));}
        exports.push(export.name().to_owned());
    }
    exports.sort();
    if exports!=["forge_fixed_fixture","forge_fixed_result_len","forge_fixed_result_ptr","memory"]{
        return Err("Incomplete fixed Python export inventory".into());
    }
    report["imports"]=json!(["forge_stage.call"]);
    report["exports"]=json!(exports);
    report["compile_ms"]=json!(started.elapsed().as_millis());
    let mut linker=Linker::new(&engine);
    linker.func_wrap("forge_stage","call",callback).map_err(string)?;
    for (index,&(name,attempts,calls,delivered,failure,ok,caught,host_failure)) in CASES.iter().enumerate(){
        let started=Instant::now();
        let mut store=Store::new(&engine,State{policy:BoxTransaction::new(binding()),peer_calls:0,host_failure,
            attempts:0,delivered:0,limits:StoreLimitsBuilder::new().memory_size(MEMORY).table_elements(10000)
                .instances(1).tables(1).memories(1).trap_on_grow_failure(true).build()});
        store.limiter(|s|&mut s.limits);
        store.set_fuel(FUEL).map_err(string)?;
        store.set_epoch_deadline(1);
        store.epoch_deadline_trap();
        let result=watchdog(&engine,||->Result<Value,String>{
            let instance=linker.instantiate(&mut store,&module).map_err(string)?;
            let call=instance.get_typed_func::<(u32,u32),u32>(&mut store,"forge_fixed_fixture").map_err(string)?;
            let ptr=instance.get_typed_func::<(),u32>(&mut store,"forge_fixed_result_ptr").map_err(string)?;
            let len=instance.get_typed_func::<(),u32>(&mut store,"forge_fixed_result_len").map_err(string)?;
            let mut seed=0;
            while seed==0{let mut b=[0;4];getrandom::fill(&mut b).map_err(string)?;seed=u32::from_le_bytes(b);}
            let status=call.call(&mut store,(index as u32,seed)).map_err(|e|format!("{e:#}; typed trap={:?}",e.downcast_ref::<wasmtime::Trap>()))?;
            let pointer=ptr.call(&mut store,()).map_err(string)? as usize;
            let length=len.call(&mut store,()).map_err(string)? as usize;
            let mem=instance.get_memory(&mut store,"memory").ok_or("Missing memory")?;
            if length>MAX_RESULT{return Err("Result quota exceeded".into());}
            let end=pointer.checked_add(length).filter(|end|*end<=mem.data_size(&store)).ok_or("Invalid result range")?;
            let result:Value=serde_json::from_slice(&mem.data(&store)[pointer..end]).map_err(string)?;
            if status!=0{return Err(format!("Guest status {status}: {result}"));}
            if call.call(&mut store,(index as u32,seed)).map_err(string)?!=1{return Err("Guest accepted reuse".into());}
            Ok(result)
        });
        let result=match result{
            Ok(value)=>value,
            Err(error)=>{
                let state=store.data();
                let row=json!({"name":name,"error":error,"attempts":state.attempts,
                    "peer_calls":state.peer_calls,"delivered":state.delivered,
                    "failure":state.policy.failure().map(|f|format!("{f:?}")),
                    "fuel_remaining":store.get_fuel().ok(),"milliseconds":started.elapsed().as_millis()});
                report["cases"].as_array_mut().unwrap().push(row.clone());
                return Err(format!("{name}: {row}"));
            }
        };
        if result["ok"].as_bool()!=Some(ok)||result.get("caught").and_then(Value::as_u64)!=caught{
            return Err(format!("{name}: unexpected Python result {result}"));
        }
        if matches!(name,"forge-box"|"fresh-recovery"|"caught-excess") &&
            (result["bodies"]!=json!(["FixtureBody"])||result["volumes_mm3"][0].as_f64()!=Some(24000.0)
                ||result["native_calls"].as_u64()!=Some(1)){
            return Err(format!("{name}: unexpected Forge geometry result {result}"));
        }
        if name=="forge-host-failure" && (result["diagnostic"]["code"]!="BACKEND_COMMAND_FAILED"
            ||result["diagnostic"]["details"]["operation"]!="solid.box"){
            return Err(format!("{name}: unexpected host diagnostic {result}"));
        }
        if name=="syntax-error" && result["diagnostic"]["code"]!="MODEL_SYNTAX_ERROR"{
            return Err(format!("{name}: unexpected syntax diagnostic {result}"));
        }
        let fuel_used=FUEL-store.get_fuel().map_err(string)?;
        let state=store.data_mut();
        let permit=state.policy.engine_finished(ok).and_then(|_|state.policy.authorize(&binding(),&reopened()));
        let authorized=permit.as_ref().is_ok_and(|p|p.binding()==&binding());
        if state.attempts!=attempts||state.peer_calls!=calls||state.policy.calls()!=calls||
            state.delivered!=delivered||state.policy.failure()!=failure||authorized!=failure.is_none(){
            return Err(format!("{name}: attempts {}, peer {}, delivered {}, failure {:?}, authorized {authorized}",
                state.attempts,state.peer_calls,state.delivered,state.policy.failure()));
        }
        let row=json!({"name":name,"attempts":attempts,"peer_calls":calls,"policy_calls":state.policy.calls(),
            "delivered":delivered,"authorized":authorized,"failure":failure.map(|f|format!("{f:?}")),
            "python":result,"fuel_used":fuel_used,"milliseconds":started.elapsed().as_millis()});
        report["cases"].as_array_mut().unwrap().push(row);
        println!("Fixed Python staging verified: {name}");
    }
    Ok(())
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

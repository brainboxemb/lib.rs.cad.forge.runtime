//! Fixed Python fixture harness consuming the same host library as the WAT gate.
use super::{SyntheticPeer,binding,reopened,string};
use forge_wasmtime_probe::{staged_box::Failure,staging::FixedPythonHost};
use serde_json::{Value,json};
use std::{fs,path::Path,time::Instant};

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
    let bytes=fs::read(path).map_err(string)?;
    let started=Instant::now();
    let mut host=FixedPythonHost::new(&bytes)?;
    report["imports"]=json!(["forge_stage.call"]);
    report["exports"]=json!(host.exports());
    report["compile_ms"]=json!(started.elapsed().as_millis());
    for (index,&(name,attempts,calls,delivered,failure,ok,caught,host_failure)) in CASES.iter().enumerate(){
        let started=Instant::now();
        let run=host.run(index as u32,binding(),SyntheticPeer{host_failure})?;
        let fuel_used=run.fuel_used;
        let mut state=run.state;
        let result=match run.guest{
            Ok(value)=>value,
            Err(error)=>{
                let row=json!({"name":name,"error":error,"attempts":state.attempts,
                    "peer_calls":state.peer_calls,"delivered":state.delivered,
                    "failure":state.policy.failure().map(|f|format!("{f:?}")),
                    "fuel_remaining":10_000_000_000u64-fuel_used,"milliseconds":started.elapsed().as_millis()});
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
        // The shared host has already latched the actual engine outcome.
        let permit=state.policy.authorize(&binding(),&reopened());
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


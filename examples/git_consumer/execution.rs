//! Independent consumer of the public runtime facade; synthetic adapter only.
use forge_wasmtime_probe::{Runtime,RuntimeConfig,GuestIdentity,RunRequest,CommandHandler,CommandRequest,
    CallContext,HandlerError,RunStatus,RuntimeEvent,EventKind,RunReport,Value,InitError,ProjectRunRequest};
use forge_wasmtime_probe::project_source::{ProjectSource,ProjectModule};
use std::{sync::{Arc,Mutex},fs,path::PathBuf,time::Duration};

const GOOD:&str=r#"from forge import Box
from _forge_host import call
import json
assert json.loads(call('future.command','{"nested":{"list":[true,1,null]},"unknown":"value"}')) == [1,True,None]
print("consumer-output-marker")
model = Box(1,2,3,name='FixtureBody')
"#;
const CAUGHT:&str=r#"from forge import Box
from _forge_host import call
try:
    call('future.command','{"nested":{"list":[true,1,null]},"unknown":"value"}')
except RuntimeError:
    pass
model = Box(1,2,3,name='FixtureBody')
"#;
const MALFORMED:&str=r#"from forge import Box
from _forge_host import call
try:
    call('future.command','{"a":1,"a":2}')
except RuntimeError:
    pass
model = Box(1,2,3,name='FixtureBody')
"#;
const QUOTA:&str=r#"from forge import Box
from _forge_host import call
for i in range(5):
    try:
        call('future.command','{"nested":{"list":[true,1,null]},"unknown":"value"}')
    except RuntimeError:
        pass
model = Box(1,2,3,name='FixtureBody')
"#;

#[derive(Clone,Copy)]
enum Fault{None,Deny,Timeout,Late,Large}
struct Handler{events:Arc<Mutex<Vec<RuntimeEvent>>>,fault:Fault}
impl CommandHandler for Handler{
    fn call(&mut self,request:CommandRequest,context:CallContext)->Result<Value,HandlerError>{
        // This is a true liveness check, not a reconstruction after execution.
        let observed={
            let events=self.events.lock().unwrap();
            events.last().is_some_and(|e|e.kind==EventKind::CommandRequest
                &&e.call_id==Some(context.call_id)&&e.command.as_deref()==Some(request.command.as_str())
                &&e.run_id==context.run_id&&e.correlation_id==context.correlation_id)
        };
        if !observed||context.remaining().is_zero(){return Err(HandlerError::Failed("Missing live event/deadline".into()));}
        match self.fault{
            Fault::Deny=>return Err(HandlerError::Denied("Consumer authorization refused".into())),
            Fault::Timeout=>return Err(HandlerError::Timeout),
            Fault::Late=>std::thread::sleep(context.remaining()+Duration::from_millis(5)),
            Fault::Large=>return Ok(Value::String("x".repeat(65537))),
            Fault::None=>(),
        }
        let parse=|text:&str|text.parse::<Value>().map_err(|e|HandlerError::Failed(e.to_string()));
        match request.command.as_str(){
            "future.command"=>{
                let expected=parse(r#"{"nested":{"list":[true,1,null]},"unknown":"value"}"#)?;
                if request.params!=expected{return Err(HandlerError::Failed("Changed generic request".into()));}
                parse("[1,true,null]")
            },
            // Known independent test fixture; these are not runtime implementations.
            "solid.box"=>{
                if request.params["body_name"]!="FixtureBody"||request.params["operation"]!="new"
                    ||request.params["length"].as_f64()!=Some(1.)||request.params["width"].as_f64()!=Some(2.)
                    ||request.params["height"].as_f64()!=Some(3.){
                    return Err(HandlerError::Failed("Unexpected fixture request".into()));
                }
                parse(r#"{"created_bodies":["FixtureBody"],"changed_bodies":[],"removed_bodies":[],"bodies":["FixtureBody"]}"#)
            },
            "inspect.measure"=>parse(r#"{"body_count":1,"bodies":[{"name":"FixtureBody","closed":true,"volume_mm3":6,"bbox":{"min":[-0.5,-1,-1.5],"max":[0.5,1,1.5]}}]}"#),
            _=>Err(HandlerError::Denied("Consumer did not grant command".into())),
        }
    }
}

pub fn qualify(module:PathBuf,manifest:PathBuf,report_path:PathBuf)->Result<(),String>{
    let bytes=fs::read(module).map_err(string)?;
    let manifest:Value=fs::read_to_string(manifest).map_err(string)?.parse().map_err(string)?;
    let id=&manifest["identity"];
    let identity=GuestIdentity{runtime_revision:field(id,"runtime_revision")?,
        forge_revision:field(id,"forge_revision")?,sha256:field(id,"sha256")?,
        abi:id["abi"].as_u64().ok_or("Missing ABI")? as u32};
    let mut config=RuntimeConfig::new(identity.clone());
    config.limits.max_calls=4;
    let mut wrong=config.clone();wrong.guest.sha256="0".repeat(64);
    if !matches!(Runtime::load(&bytes,wrong),Err(InitError::GuestIdentity)){
        return Err("Guest hash mismatch was not rejected".into());
    }
    let mut runtime=Runtime::load(&bytes,config).map_err(string)?;
    if runtime.info().guest.sha256!=identity.sha256||runtime.info().limits.max_calls!=4{
        return Err("Wrong effective runtime info".into());
    }
    let probe=runtime.probe(|event:&RuntimeEvent|println!("{}",event.to_json()));
    if !probe.abi_loaded||!probe.denial_observed||!probe.python_forge_roundtrip||!probe.recovery_observed{
        return Err(format!("Probe failed: {probe:?}"));
    }
    let mut rows=Vec::new();
    for (name,source,fault,status,dispatched,delivered) in [
        ("generic-roundtrip",GOOD,Fault::None,RunStatus::Completed,3,3),
        ("consumer-denied",CAUGHT,Fault::Deny,RunStatus::Denied,1,0),
        ("malformed-json",MALFORMED,Fault::None,RunStatus::InvalidTransport,0,0),
        ("handler-timeout",CAUGHT,Fault::Timeout,RunStatus::Timeout,1,0),
        ("late-handler",CAUGHT,Fault::Late,RunStatus::Timeout,1,0),
        ("large-reply",CAUGHT,Fault::Large,RunStatus::LimitExceeded,1,0),
        ("call-quota",QUOTA,Fault::None,RunStatus::LimitExceeded,4,4),
        ("invalid-source"," ",Fault::None,RunStatus::InvalidRequest,0,0),
        ("fresh-recovery",GOOD,Fault::None,RunStatus::Completed,3,3),
    ]{
        let events=Arc::new(Mutex::new(Vec::new()));
        let target=events.clone();
        let report=runtime.run(RunRequest{source,correlation_id:Some(name)},
            Handler{events:events.clone(),fault},move|e:&RuntimeEvent|{
                println!("{}",e.to_json());target.lock().unwrap().push(e.clone());
            });
        if report.status!=status||report.metrics.dispatched!=dispatched||report.metrics.delivered!=delivered{
            return Err(format!("{name}: unexpected report {report:?}"));
        }
        let events=events.lock().unwrap();
        verify_events(&report,&events,name)?;
        if status==RunStatus::Completed{
            let guest=report.guest.as_ref().ok_or("Missing guest result")?;
            if guest["bodies"].get(0).and_then(Value::as_str)!=Some("FixtureBody")
                ||guest["volumes_mm3"].get(0).and_then(Value::as_f64)!=Some(6.)
                ||!guest["log"]["text"].as_str().is_some_and(|s|s.contains("consumer-output-marker")){
                return Err(format!("Missing actual Forge result/log: {guest}"));
            }
            let commands:Vec<_>=events.iter().filter(|e|e.kind==EventKind::CommandRequest)
                .filter_map(|e|e.command.as_deref()).collect();
            if commands!=["future.command","solid.box","inspect.measure"]{return Err("Unexpected command trace".into());}
        }
        rows.push(object(name,&report,&events));
        println!("Independent execution consumer verified: {name}");
    }
    let evidence=format!("{{\"result\":\"passed\",\"probe_recovery\":true,\"guest_sha256\":\"{}\",\"cases\":[{}]}}",
        identity.sha256,rows.join(","));
    fs::write(report_path,evidence).map_err(string)?;
    Ok(())
}

fn verify_events(report:&RunReport,events:&[RuntimeEvent],name:&str)->Result<(),String>{
    if events.first().map(|e|e.kind)!=Some(EventKind::RunStarted)
        ||events.last().map(|e|e.kind)!=Some(if report.completed(){EventKind::RunCompleted}else{EventKind::RunFailed})
        ||report.last_event_sequence!=events.len() as u64||report.events_dropped!=0||report.sink_failed{
        return Err(format!("{name}: incomplete event stream"));
    }
    for (i,e) in events.iter().enumerate(){
        if e.sequence!=i as u64+1||e.run_id!=report.run_id||e.correlation_id.as_deref()!=Some(name)
            ||e.payload.is_some()||(i>0&&e.elapsed<events[i-1].elapsed){
            return Err(format!("{name}: event envelope mismatch"));
        }
    }
    let attempts=events.iter().filter(|e|e.kind==EventKind::CommandAttempt).count();
    let terminal=events.iter().filter(|e|matches!(e.kind,EventKind::CommandResponse|EventKind::CommandDenied|EventKind::CommandError|EventKind::CommandTimeout)).count();
    if attempts!=report.metrics.attempted||terminal!=attempts||report.metrics.failed!=attempts-report.metrics.delivered{
        return Err(format!("{name}: event/counter mismatch"));
    }
    for attempt in events.iter().filter(|e|e.kind==EventKind::CommandAttempt){
        if events.iter().filter(|e|e.call_id==attempt.call_id&&matches!(e.kind,
            EventKind::CommandResponse|EventKind::CommandDenied|EventKind::CommandError|EventKind::CommandTimeout)).count()!=1{
            return Err(format!("{name}: unmatched callback attempt"));
        }
    }
    Ok(())
}
fn object(name:&str,report:&RunReport,events:&[RuntimeEvent])->String{
    format!("{{\"name\":\"{name}\",\"status\":\"{}\",\"attempted\":{},\"dispatched\":{},\"delivered\":{},\"events\":[{}]}}",
        report.status.as_str(),report.metrics.attempted,report.metrics.dispatched,report.metrics.delivered,
        events.iter().map(|e|e.to_json().to_string()).collect::<Vec<_>>().join(","))
}
fn field(v:&Value,key:&str)->Result<String,String>{v[key].as_str().map(str::to_owned).ok_or_else(||format!("Missing {key}"))}
fn string(e:impl std::fmt::Display)->String{e.to_string()}

/// Exercise actual v2 guest with the same independent handler used for the single-source fixture.
pub fn qualify_project(v1_module:PathBuf,v1_manifest:PathBuf,project_manifest:PathBuf,validation_report:PathBuf)->Result<(),String>{
    let candidate:Value=fs::read_to_string(&project_manifest).map_err(string)?.parse().map_err(string)?;
    let base=project_manifest.parent().ok_or("Missing project manifest directory")?;
    let manifest=base.join(field(&candidate,"execution_manifest")?);
    let doc:Value=fs::read_to_string(&manifest).map_err(string)?.parse().map_err(string)?;
    let module=base.join(field(&doc,"guest")?);
    let output=validation_report.parent().ok_or("Missing report directory")?;
    qualify(module.clone(),manifest.clone(),output.join("project-v2-single-source.json"))?;
    let identity=|value:&Value|->Result<GuestIdentity,String>{
        let id=&value["identity"];
        Ok(GuestIdentity{runtime_revision:field(id,"runtime_revision")?,
            forge_revision:field(id,"forge_revision")?,sha256:field(id,"sha256")?,
            abi:id["abi"].as_u64().ok_or("Missing ABI")? as u32})
    };
    let old:Value=fs::read_to_string(v1_manifest).map_err(string)?.parse().map_err(string)?;
    let old_id=identity(&old)?;
    let id=identity(&doc)?;
    let mut old_runtime=Runtime::load(&fs::read(v1_module).map_err(string)?,RuntimeConfig::new(old_id)).map_err(string)?;
    let bytes=fs::read(module).map_err(string)?;
    let mut wrong=id.clone();wrong.abi=1;
    if Runtime::load(&bytes,RuntimeConfig::new(wrong)).is_ok(){return Err("V2 export inventory accepted as v1".into());}
    let mut config=RuntimeConfig::new(id.clone());config.limits.max_calls=4;
    let mut runtime=Runtime::load(&bytes,config).map_err(string)?;
    let project=ProjectSource::new("model.py".into(),"from models import helper\nmodel = helper.make()\n".into(),vec![
        ProjectModule::Namespace{name:"models".into()},
        ProjectModule::Module{name:"models.helper".into(),source:r#"import json
from forge import Box
from _forge_host import call
def make():
    assert json.loads(call('future.command','{"nested":{"list":[true,1,null]},"unknown":"value"}')) == [1,True,None]
    print("consumer-output-marker")
    return Box(1,2,3,name='FixtureBody')
"#.into()},
    ]).map_err(string)?;
    let mut rows=Vec::new();
    let mut project_hash=None;
    for (name,use_v1,fault,status,dispatched,delivered) in [
        ("v1-project-denied",true,Fault::None,RunStatus::InvalidRequest,0,0),
        ("project-roundtrip",false,Fault::None,RunStatus::Completed,3,3),
        ("project-denied",false,Fault::Deny,RunStatus::Denied,1,0),
        ("project-recovery",false,Fault::None,RunStatus::Completed,3,3),
    ]{
        let selected=if use_v1{&mut old_runtime}else{&mut runtime};
        let events=Arc::new(Mutex::new(Vec::new()));let target=events.clone();
        let report=selected.run_project(ProjectRunRequest{project:&project,correlation_id:Some(name)},
            Handler{events:events.clone(),fault},move|e:&RuntimeEvent|target.lock().unwrap().push(e.clone()));
        if report.status!=status||report.metrics.dispatched!=dispatched||report.metrics.delivered!=delivered{
            return Err(format!("{name}: unexpected project report {report:?}"));
        }
        let events=events.lock().unwrap();
        verify_events(&report,&events,name)?;
        let meta=&events[0].details;
        let hash=field(meta,"project_sha256")?;
        if hash.len()!=64||project_hash.as_ref().is_some_and(|p|p!=&hash)
            ||meta["source_bytes"].as_u64()!=Some(project.source_bytes() as u64)
            ||meta["project_wire_bytes"].as_u64()!=Some(project.encode().len() as u64)
            ||meta["project_module_count"]!=2||!meta["source_sha256"].is_null(){
            return Err("Wrong project identity metadata".into());
        }
        project_hash=Some(hash);
        if status==RunStatus::Completed{
            let guest=report.guest.as_ref().ok_or("Missing project guest result")?;
            if guest["bodies"].get(0).and_then(Value::as_str)!=Some("FixtureBody")
                ||guest["volumes_mm3"].get(0).and_then(Value::as_f64)!=Some(6.)
                ||!guest["log"]["text"].as_str().is_some_and(|s|s.contains("consumer-output-marker")){
                return Err(format!("Unexpected synthetic project result: {guest}"));
            }
            let commands:Vec<_>=events.iter().filter(|e|e.kind==EventKind::CommandRequest)
                .filter_map(|e|e.command.as_deref()).collect();
            if commands!=["future.command","solid.box","inspect.measure"]{return Err("Wrong project command trace".into());}
        }
        println!("Project execution verified: {name}, status={}, delivered={delivered}",report.status.as_str());
        rows.push(object(name,&report,&events));
    }
    let evidence=format!("{{\"scope\":\"branch-only project execution; synthetic peer; no CAD\",\"guest_sha256\":\"{}\",\"runtime_revision\":\"{}\",\"forge_revision\":\"{}\",\"cases\":[{}]}}",
        id.sha256,id.runtime_revision,id.forge_revision,rows.join(","));
    fs::write(output.join("project-execution-candidate.json"),evidence).map_err(string)?;
    Ok(())
}

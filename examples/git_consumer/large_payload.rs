//! Independent public consumer; generic JSON and actual complete PNG fixtures.
use forge_wasmtime_probe::{Runtime,RuntimeConfig,GuestIdentity,TransportLimits,InitError,RunRequest,
    CommandHandler,CommandRequest,CallContext,HandlerError,RunStatus,RuntimeEvent,EventKind,Value};
use std::{fs,path::PathBuf,sync::{Arc,Mutex}};

const MAX_REQUEST:usize=256*1024;
const MAX_REPLY:usize=4*1024*1024;
const MARKER:&str="LARGE_PAYLOAD_COMPLETE";

struct Reply{
    expected:usize,
    value:Value,
}
impl CommandHandler for Reply{
    fn call(&mut self,request:CommandRequest,_:CallContext)->Result<Value,HandlerError>{
        if request.command!="future.large"{return Err(HandlerError::Denied("unexpected command".into()));}
        let valid=if self.expected==2{request.params.as_object().is_some_and(|o|o.is_empty())}else{
            request.params.as_object().is_some_and(|o|o.len()==1)
                &&request.params["p"].as_str().is_some_and(|s|s.len()+8==self.expected&&s.bytes().all(|b|b==b'x'))
        };
        if !valid{return Err(HandlerError::Failed("request content changed".into()));}
        Ok(std::mem::take(&mut self.value))
    }
}
pub fn qualify(manifest:PathBuf,output:PathBuf)->Result<(),String>{
    let doc:Value=fs::read_to_string(&manifest).map_err(string)?.parse().map_err(string)?;
    let dir=manifest.parent().ok_or("Missing manifest directory")?;
    let module=dir.join(field(&doc,"guest")?);
    let bytes=fs::read(&module).map_err(string)?;
    let id=&doc["identity"];
    let identity=GuestIdentity{runtime_revision:field(id,"runtime_revision")?,forge_revision:field(id,"forge_revision")?,
        sha256:field(id,"sha256")?,abi:id["abi"].as_u64().ok_or("Missing ABI")? as u32};
    let config=RuntimeConfig::new(identity.clone());
    let limits=TransportLimits::default();
    if limits.max_request_bytes!=MAX_REQUEST||limits.max_reply_bytes!=MAX_REPLY{return Err("Unexpected negotiated default".into());}
    for bad in [
        TransportLimits{max_request_bytes:4095,max_reply_bytes:MAX_REPLY},
        TransportLimits{max_request_bytes:MAX_REQUEST+1,max_reply_bytes:MAX_REPLY},
        TransportLimits{max_request_bytes:MAX_REQUEST,max_reply_bytes:65535},
        TransportLimits{max_request_bytes:MAX_REQUEST,max_reply_bytes:MAX_REPLY+1},
    ]{
        if !matches!(Runtime::load_with_transport_limits(&bytes,config.clone(),bad),Err(InitError::Configuration)){
            return Err("Invalid candidate limits accepted".into());
        }
    }
    let mut wrong=config.clone();wrong.guest.abi=1;
    if Runtime::load_with_transport_limits(&bytes,wrong.clone(),limits).is_ok()||Runtime::load(&bytes,wrong).is_ok(){
        return Err("ABI 2 guest accepted as v1".into());
    }
    // Same new guest with explicit old bounds: prove all nine public cases.
    super::execution::qualify(module,manifest.clone(),dir.join("large-v2-single-source.json"))?;
    // The ordinary ABI 2 loader now chooses larger negotiated defaults.
    let mut runtime=Runtime::load(&bytes,config.clone()).map_err(string)?;
    if runtime.info().max_request_bytes!=MAX_REQUEST||runtime.info().max_reply_bytes!=MAX_REPLY{
        return Err("Wrong candidate effective limits".into());
    }
    let mut rows=Vec::new();
    for (name,size,status,dispatched,delivered) in [
        ("request-edge",MAX_REQUEST,RunStatus::GuestFailed,1,1),
        ("request-over",MAX_REQUEST+1,RunStatus::LimitExceeded,0,0),
    ]{
        let source=format!(r#"from _forge_host import call
raw = '{{"p":"' + 'x'*{} + '"}}'
assert call('future.large',raw) == '{{}}'
raise RuntimeError('{MARKER}')
"#,size-8);
        rows.push(run(&mut runtime,name,&source,size,"{}".parse().unwrap(),status,dispatched,delivered,false,None)?);
    }
    for (name,size,status,delivered) in [
        ("reply-edge",MAX_REPLY,RunStatus::GuestFailed,1),
        ("reply-over",MAX_REPLY+1,RunStatus::LimitExceeded,0),
    ]{
        let source=format!(r#"from _forge_host import call
raw = call('future.large','{{}}')
assert raw == '"' + 'x'*{} + '"'
raise RuntimeError('{MARKER}')
"#,size-2);
        rows.push(run(&mut runtime,name,&source,2,Value::String("x".repeat(size-2)),status,1,delivered,false,None)?);
    }
    let mut aggregate=config;
    aggregate.limits.max_exchange_bytes=4096;
    let mut small=Runtime::load_with_transport_limits(&bytes,aggregate,limits).map_err(string)?;
    let source=format!(r#"from _forge_host import call
call('future.large','{{"p":"' + 'x'*4089 + '"}}')
raise RuntimeError('{MARKER}')
"#);
    rows.push(run(&mut small,"aggregate",&source,4097,"{}".parse().unwrap(),RunStatus::LimitExceeded,0,0,false,None)?);
    let fixtures:Value=fs::read_to_string(dir.join("large-payload-fixtures.json")).map_err(string)?.parse().map_err(string)?;
    for fixture in fixtures["cases"].as_array().ok_or("Missing fixture cases")?{
        let name=field(fixture,"name")?;
        let encoding=field(fixture,"encoding")?;
        let digest=field(fixture,"sha256")?;
        let decode=if encoding=="array"{"data = bytes(reply['bytes'])"}else{"data = binascii.a2b_base64(reply['bytes'])"};
        let size=fixture["bytes"].as_u64().ok_or("Missing bytes")?;
        let width=fixture["width"].as_u64().ok_or("Missing width")?;
        let height=fixture["height"].as_u64().ok_or("Missing height")?;
        let source=format!(r#"from _forge_host import call
from _sha256 import sha256
import binascii
import json
reply = json.loads(call('future.large','{{}}'))
assert reply['mime'] == 'image/png'
{decode}
assert len(data) == {size}
assert data[:8] == b'\x89PNG\r\n\x1a\n'
assert int.from_bytes(data[16:20],'big') == {width}
assert int.from_bytes(data[20:24],'big') == {height}
assert sha256(data).hexdigest() == '{digest}' == reply['sha256']
raise RuntimeError('{MARKER}')
"#);
        rows.push(run(&mut runtime,&name,&source,2,fixture["payload"].clone(),RunStatus::GuestFailed,1,1,
            name=="png-array-512",Some(fixture))?);
    }
    let reuse=qualify_reuse(&mut runtime)?;
    let probe=runtime.probe(|_:&RuntimeEvent|{});
    let recovery=probe.denial_observed&&probe.python_forge_roundtrip&&probe.recovery_observed;
    if !recovery{return Err("Fresh probe recovery failed".into());}
    let report=object([
        ("scope",Value::from("synthetic complete PNG transport; no native CAD")),
        ("runtime_revision",Value::from(identity.runtime_revision)),("forge_revision",Value::from(identity.forge_revision)),
        ("guest_sha256",Value::from(identity.sha256)),("recovery",Value::from(recovery)),("cases",Value::Array(rows)),
        ("buffer_reuse",reuse),
    ]);
    fs::write(output,report.to_string()).map_err(string)?;
    Ok(())
}
#[allow(clippy::too_many_arguments)]
fn run(runtime:&mut Runtime,name:&str,source:&str,request_bytes:usize,reply:Value,expected:RunStatus,
    dispatched:usize,delivered:usize,exploratory:bool,fixture:Option<&Value>)->Result<Value,String>{
    let planned=reply.to_string().len();
    let events=Arc::new(Mutex::new(Vec::new()));let target=events.clone();
    let report=runtime.run(RunRequest{source,correlation_id:Some(name)},Reply{expected:request_bytes,value:reply},
        move|e:&RuntimeEvent|target.lock().unwrap().push(e.clone()));
    let verified=report.status==RunStatus::GuestFailed&&report.guest.as_ref().is_some_and(|v|v.to_string().contains(MARKER));
    let resource_failure=exploratory&&matches!(report.status,RunStatus::LimitExceeded|RunStatus::Timeout);
    if !resource_failure&&(report.status!=expected||report.metrics.dispatched!=dispatched||report.metrics.delivered!=delivered
        ||(delivered>0&&(!verified||report.metrics.response_bytes!=planned))){
        return Err(format!("{name}: unexpected outcome {report:?}"));
    }
    let events=events.lock().unwrap();
    let raw_payload_logged=events.iter().any(|e|e.payload.is_some());
    if raw_payload_logged||report.events_dropped!=0||report.sink_failed{
        return Err("Invalid event bounds".into());
    }
    let started=&events.first().ok_or("Missing started event")?.details;
    if started["max_request_bytes"].as_u64()!=Some(MAX_REQUEST as u64)||started["max_reply_bytes"].as_u64()!=Some(MAX_REPLY as u64){
        return Err("Missing candidate limits in events".into());
    }
    let attempt=events.iter().find(|e|e.kind==EventKind::CommandAttempt).ok_or("Missing callback attempt")?;
    if attempt.details["declared_request_bytes"].as_u64()!=Some(request_bytes as u64)
        ||attempt.details["declared_reply_capacity_bytes"].as_u64()!=Some(MAX_REPLY as u64){
        return Err("Guest did not use negotiated capacity".into());
    }
    let mut row=object([
        ("name",Value::from(name)),("status",Value::from(report.status.as_str())),
        ("dispatched",Value::from(report.metrics.dispatched)),("delivered",Value::from(report.metrics.delivered)),
        ("request_bytes",Value::from(report.metrics.request_bytes)),("response_bytes",Value::from(report.metrics.response_bytes)),
        ("planned_reply_bytes",Value::from(planned)),("integrity_verified",Value::from(verified)),
        ("fuel_used",report.metrics.fuel_used.map_or(Value::Null,Value::from)),
        ("final_memory_bytes",report.metrics.final_memory_bytes.map_or(Value::Null,Value::from)),
        ("milliseconds",Value::from(report.duration.as_secs_f64()*1000.)),
        ("raw_payload_logged",Value::from(raw_payload_logged)),
        ("events",Value::Array(events.iter().map(RuntimeEvent::to_json).collect())),
    ]);
    if let Some(fixture)=fixture{
        row["image_bytes"]=fixture["bytes"].clone();row["image_sha256"]=fixture["sha256"].clone();
        row["width"]=fixture["width"].clone();row["height"]=fixture["height"].clone();
    }
    println!("Large payload candidate {name}: {}",row);
    Ok(row)
}
fn object<const N:usize>(entries:[(&str,Value);N])->Value{
    Value::Object(entries.into_iter().map(|(key,value)|(key.to_owned(),value)).collect())
}
fn field(v:&Value,key:&str)->Result<String,String>{v[key].as_str().map(str::to_owned).ok_or_else(||format!("Missing {key}"))}
fn string(e:impl std::fmt::Display)->String{e.to_string()}

fn qualify_reuse(runtime:&mut Runtime)->Result<Value,String>{
    struct Series{count:usize}
    impl CommandHandler for Series{
        fn call(&mut self,request:CommandRequest,_:CallContext)->Result<Value,HandlerError>{
            if request.command!="future.series"||request.params["i"].as_u64()!=Some(self.count as u64){
                return Err(HandlerError::Failed("Unexpected series request".into()));
            }
            let result=if self.count==0{Value::String("x".repeat(1024*1024))}else{
                Value::from(self.count)
            };
            self.count+=1;
            Ok(result)
        }
    }
    let source=format!(r#"from _forge_host import call
import json
for i in range(128):
    raw=call('future.series',json.dumps({{'i':i}}))
    if i == 0:
        assert raw == '"'+'x'*(1024*1024)+'"'
    else:
        assert raw == str(i)
raise RuntimeError('{MARKER}')
"#);
    let events=Arc::new(Mutex::new(Vec::new()));let target=events.clone();
    let report=runtime.run(RunRequest{source:&source,correlation_id:Some("buffer-reuse")},Series{count:0},
        move|e:&RuntimeEvent|target.lock().unwrap().push(e.clone()));
    let verified=report.status==RunStatus::GuestFailed&&report.guest.as_ref().is_some_and(|v|v.to_string().contains(MARKER));
    if !verified||report.metrics.attempted!=128||report.metrics.dispatched!=128||report.metrics.delivered!=128
        ||events.lock().unwrap().iter().any(|e|e.payload.is_some()){
        return Err(format!("Negotiated buffer reuse failed: {report:?}"));
    }
    let row=object([("integrity_verified",Value::from(verified)),("delivered",Value::from(report.metrics.delivered)),
        ("response_bytes",Value::from(report.metrics.response_bytes)),("fuel_used",report.metrics.fuel_used.map_or(Value::Null,Value::from)),
        ("final_memory_bytes",report.metrics.final_memory_bytes.map_or(Value::Null,Value::from)),
        ("milliseconds",Value::from(report.duration.as_secs_f64()*1000.))]);
    println!("Large payload reusable buffer: {row}");
    Ok(row)
}

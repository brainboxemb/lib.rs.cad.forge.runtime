//! Test-only independent consumer; artifact storage/authorization is not Runtime.
use forge_wasmtime_probe::{Runtime,RuntimeConfig,GuestIdentity,RunRequest,CommandHandler,CommandRequest,CallContext,
    HandlerError,RunStatus,RuntimeEvent,Value};
use sha2::{Digest,Sha256};
use std::{fs,io::Read,path::PathBuf,sync::{Arc,Mutex}};

const MARKER:&str="ARTIFACT_PROBE_COMPLETE";
struct Artifact{owner:String,handle:String,bytes:Vec<u8>}
#[derive(Default)]
struct Store{artifact:Option<Artifact>}
impl Store{
    fn read(&self,owner:&str,handle:&str)->Option<&[u8]>{
        self.artifact.as_ref().filter(|a|a.owner==owner&&a.handle==handle).map(|a|a.bytes.as_slice())
    }
    fn clear(&mut self){self.artifact=None;}
}
struct Handler{
    store:Arc<Mutex<Store>>,path:PathBuf,expected:usize,digest:String,limit:usize,granted:bool,
}
impl CommandHandler for Handler{
    fn call(&mut self,request:CommandRequest,context:CallContext)->Result<Value,HandlerError>{
        if !self.granted||request.command!="future.artifact"||!request.params.as_object().is_some_and(|o|o.is_empty()){
            return Err(HandlerError::Denied("Artifact not granted".into()));
        }
        let mut bytes=Vec::new();
        fs::File::open(&self.path).map_err(failed)?.take(self.limit as u64+1).read_to_end(&mut bytes).map_err(failed)?;
        if context.remaining().is_zero(){return Err(HandlerError::Timeout);}
        if bytes.len()>self.limit||bytes.len()!=self.expected||hash(&bytes)!=self.digest{
            return Err(HandlerError::Failed("Artifact length or digest mismatch".into()));
        }
        let handle=format!("{}-artifact",context.run_id);
        let reply=object([("artifact_id",Value::from(handle.clone())),("mime",Value::from("image/png")),
            ("bytes",Value::from(bytes.len())),("sha256",Value::from(self.digest.clone()))]);
        let mut store=self.store.lock().unwrap();
        if store.artifact.is_some(){return Err(HandlerError::Failed("Artifact already stored".into()));}
        store.artifact=Some(Artifact{owner:context.run_id,handle,bytes});
        Ok(reply)
    }
}
pub fn qualify(module:PathBuf,manifest:PathBuf,input:PathBuf,output:PathBuf)->Result<(),String>{
    let doc:Value=fs::read_to_string(manifest).map_err(string)?.parse().map_err(string)?;
    let id=&doc["identity"];
    let identity=GuestIdentity{runtime_revision:field(id,"runtime_revision")?,forge_revision:field(id,"forge_revision")?,
        sha256:field(id,"sha256")?,abi:id["abi"].as_u64().ok_or("Missing ABI")? as u32};
    let mut runtime=Runtime::load(&fs::read(module).map_err(string)?,RuntimeConfig::new(identity.clone())).map_err(string)?;
    if runtime.info().max_request_bytes!=4096||runtime.info().max_reply_bytes!=65536{return Err("Expected v1 defaults".into());}
    let fixture:Value=fs::read_to_string(&input).map_err(string)?.parse().map_err(string)?;
    let dir=input.parent().ok_or("Missing fixture directory")?;
    let path=dir.join("artifact-proof-source.png");
    let corrupt=dir.join("artifact-proof-corrupt.png");
    let expected=fixture["bytes"].as_u64().ok_or("Missing length")? as usize;
    let digest=field(&fixture,"sha256")?;
    let original=fs::read(&path).map_err(string)?;
    if original.len()!=expected||hash(&original)!=digest||expected<=4*1024*1024{return Err("Bad full image fixture".into());}
    let mut altered=original.clone();altered[100]^=1;fs::write(&corrupt,altered).map_err(string)?;
    let store=Arc::new(Mutex::new(Store::default()));
    let source=format!(r#"from _forge_host import call
import json
r = json.loads(call('future.artifact','{{}}'))
assert r['mime'] == 'image/png'
assert r['bytes'] == {expected}
assert r['sha256'] == '{digest}'
assert len(r['artifact_id']) > 8
raise RuntimeError('{MARKER}')
"#);
    let mut cases=Vec::new();let mut metadata=0;
    for (name,file,grant,limit,status) in [
        ("allowed",&path,true,8*1024*1024,RunStatus::GuestFailed),
        ("denied",&path,false,8*1024*1024,RunStatus::Denied),
        ("corrupt",&corrupt,true,8*1024*1024,RunStatus::HandlerFailed),
        ("oversize",&path,true,4*1024*1024,RunStatus::HandlerFailed),
        ("recovery",&path,true,8*1024*1024,RunStatus::GuestFailed),
    ]{
        let events=Arc::new(Mutex::new(Vec::new()));let target=events.clone();
        let report=runtime.run(RunRequest{source:&source,correlation_id:Some(name)},
            Handler{store:store.clone(),path:file.to_owned(),expected,digest:digest.clone(),limit,granted:grant},
            move|e:&RuntimeEvent|target.lock().unwrap().push(e.clone()));
        if report.status!=status||report.metrics.dispatched!=1||events.lock().unwrap().iter().any(|e|e.payload.is_some()){
            return Err(format!("{name}: invalid artifact run {report:?}"));
        }
        cases.push(Value::from(name));
        let mut s=store.lock().unwrap();
        if status==RunStatus::GuestFailed{
            if !report.guest.as_ref().is_some_and(|v|v.to_string().contains(MARKER))||report.metrics.delivered!=1
                ||report.metrics.response_bytes>512{return Err("Missing artifact metadata probe".into());}
            let handle=format!("{}-artifact",report.run_id);
            let received=s.read(&report.run_id,&handle).ok_or("Missing scoped artifact")?;
            if received!=original||hash(received)!=digest{return Err("Full image differs".into());}
            if name=="allowed"{
                metadata=report.metrics.response_bytes;
                fs::write(dir.join("artifact-proof.png"),received).map_err(string)?;
                if s.read("other-run",&handle).is_some(){return Err("Cross-run artifact access".into());}
                cases.push(Value::from("wrong-run"));
                if s.read(&report.run_id,"wrong-handle").is_some(){return Err("Wrong handle accepted".into());}
                cases.push(Value::from("wrong-handle"));
            }
            s.clear();
            if s.read(&report.run_id,&handle).is_some(){return Err("Artifact survived cleanup".into());}
            if name=="allowed"{cases.push(Value::from("cleanup"));}
        }else if s.artifact.is_some()||report.metrics.delivered!=0{
            return Err("Denied/failed artifact exposed bytes".into());
        }
    }
    fs::remove_file(corrupt).map_err(string)?;
    let evidence=object([
        ("scope",Value::from("host-owned artifact example; no native CAD")),("guest_sha256",Value::from(identity.sha256)),
        ("image_bytes",Value::from(expected)),("image_sha256",Value::from(digest)),("metadata_reply_bytes",Value::from(metadata)),
        ("cases",Value::Array(cases)),("raw_payload_logged",Value::Bool(false)),
    ]);
    println!("Host artifact proof: {evidence}");
    fs::write(output,evidence.to_string()).map_err(string)?;
    Ok(())
}
fn object<const N:usize>(entries:[(&str,Value);N])->Value{
    Value::Object(entries.into_iter().map(|(key,value)|(key.to_owned(),value)).collect())
}
fn field(v:&Value,key:&str)->Result<String,String>{v[key].as_str().map(str::to_owned).ok_or_else(||format!("Missing {key}"))}
fn hash(data:&[u8])->String{format!("{:x}",Sha256::digest(data))}
fn failed(e:impl std::fmt::Display)->HandlerError{HandlerError::Failed(e.to_string())}
fn string(e:impl std::fmt::Display)->String{e.to_string()}

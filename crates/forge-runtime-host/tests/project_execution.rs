//! Actual negotiated project guest using the public Runtime and a synthetic command handler.
#![cfg(all(feature="qualification",feature="execution"))]
use forge_wasmtime_probe::{Runtime,RuntimeConfig,GuestIdentity,RunRequest,ProjectRunRequest,CommandHandler,CommandRequest,CallContext,HandlerError,RunStatus,RuntimeEvent,EventKind,NoEvents,Value,PROJECT_ABI};
use forge_wasmtime_probe::project_source::{ProjectSource,ProjectModule};
use serde_json::json;
use sha2::{Digest,Sha256};
use std::{fs,path::Path,sync::{Arc,Mutex}};

fn load(abi:u32)->(Vec<u8>,RuntimeConfig){
    let name=if abi==1{"execution-guest.json".to_owned()}else{format!("execution-guest-v{abi}.json")};
    let root=std::env::var("FORGE_EXECUTION_GUEST_DIR").unwrap();
    let dir=Path::new(&root);
    let doc:Value=serde_json::from_slice(&fs::read(dir.join(name)).unwrap()).unwrap();
    let id=&doc["identity"];
    let bytes=fs::read(dir.join(doc["guest"].as_str().unwrap())).unwrap();
    let config=RuntimeConfig::new(GuestIdentity{
        runtime_revision:id["runtime_revision"].as_str().unwrap().into(),
        forge_revision:id["forge_revision"].as_str().unwrap().into(),
        sha256:id["sha256"].as_str().unwrap().into(),
        abi:id["abi"].as_u64().unwrap() as u32,
    });
    assert_eq!(config.guest.abi,abi);
    (bytes,config)
}
struct Handler{width:f64,denied:bool}
impl CommandHandler for Handler{
    fn call(&mut self,request:CommandRequest,_:CallContext)->Result<Value,HandlerError>{
        if self.denied{return Err(HandlerError::Denied("Fixture denies".into()));}
        match request.command.as_str(){
            "future.echo"=>{
                assert_eq!(request.params,json!({"p":"x".repeat(8192)}));
                Ok(Value::String("r".repeat(100_000)))
            },
            "solid.box"=>{
                assert_eq!(request.params["body_name"],"FixtureBody");
                assert_eq!(request.params["operation"],"new");
                assert_eq!(request.params["length"].as_f64(),Some(self.width));
                assert_eq!(request.params["width"].as_f64(),Some(2.));
                assert_eq!(request.params["height"].as_f64(),Some(3.));
                Ok(json!({"created_bodies":["FixtureBody"],"changed_bodies":[],"removed_bodies":[],"bodies":["FixtureBody"]}))
            },
            "inspect.measure"=>Ok(json!({"body_count":1,"bodies":[{"name":"FixtureBody","closed":true,"volume_mm3":self.width*6.,
                "bbox":{"min":[-self.width/2.,-1.,-1.5],"max":[self.width/2.,1.,1.5]}}]})),
            _=>Err(HandlerError::Denied("Unexpected command".into())),
        }
    }
}
const ENTRY:&str="import HubPanel\nmodel = HubPanel.make()\n";
fn helper(width:u32)->String{
    format!("from cbpf import Box\nfrom _forge_host import call\nimport json\ndef make():\n    assert json.loads(call('future.echo',json.dumps({{'p':'x'*8192}}))) == 'r'*100000\n    return Box({width},2,3,name='FixtureBody')\n")
}
fn project(width:u32)->ProjectSource{
    ProjectSource::new("model.py".into(),ENTRY.into(),vec![ProjectModule::Module{name:"HubPanel".into(),source:helper(width)}]).unwrap()
}
fn run(runtime:&mut Runtime,project:&ProjectSource,width:f64,denied:bool,expected:RunStatus)->Value{
    let events=Arc::new(Mutex::new(Vec::new()));let target=events.clone();
    let report=runtime.run_project(ProjectRunRequest{project,correlation_id:Some("project-fixture")},Handler{width,denied},
        move|e:&RuntimeEvent|target.lock().unwrap().push(e.clone()));
    assert_eq!(report.status,expected,"{report:?}");
    let events=events.lock().unwrap();
    assert_eq!(events[0].kind,EventKind::RunStarted);
    let start=&events[0].details;
    assert_eq!(start["project_sha256"],format!("{:x}",Sha256::digest(project.encode())));
    assert_eq!(start["source_bytes"],project.source_bytes());
    assert_eq!(start["module_count"],project.modules().len());
    assert_eq!(start["project_wire_bytes"],project.encode().len());
    assert!(start.get("source_sha256").is_none());
    assert!(!start.to_string().contains("HubPanel.py"));
    assert!(events.iter().all(|e|e.payload.is_none()));
    assert_eq!(events.last().unwrap().kind,if report.completed(){EventKind::RunCompleted}else{EventKind::RunFailed});
    if expected==RunStatus::Completed{
        assert_eq!(report.metrics.dispatched,3);
        assert_eq!(report.metrics.delivered,3);
        assert_eq!(report.guest.as_ref().unwrap()["volumes_mm3"][0].as_f64(),Some(width*6.));
        let attempt=events.iter().find(|e|e.kind==EventKind::CommandAttempt).unwrap();
        assert_eq!(attempt.details["declared_reply_capacity_bytes"],4*1024*1024);
    }else if expected==RunStatus::Denied{
        assert_eq!(report.metrics.dispatched,1);
        assert_eq!(report.metrics.delivered,0);
    }else{
        assert_eq!(report.metrics.dispatched,0);
    }
    report.guest.unwrap_or(Value::Null)
}
#[test]
#[ignore="requires exact separately built ABI 1, 2 and 3 guests"]
fn public_project_execution_and_compatibility(){
    let (bytes,config)=load(PROJECT_ABI);
    let good=project(1);
    for abi in [1,2]{
        let (old,old_config)=load(abi);
        let mut wrong=config.clone();wrong.guest.abi=abi;
        assert!(Runtime::load(&bytes,wrong).is_err());
        let mut wrong=old_config.clone();wrong.guest.abi=PROJECT_ABI;
        assert!(Runtime::load(&old,wrong).is_err());
        let mut runtime=Runtime::load(&old,old_config).unwrap();
        let rejected=runtime.run_project(ProjectRunRequest{project:&good,correlation_id:None},Handler{width:1.,denied:false},NoEvents);
        assert_eq!(rejected.status,RunStatus::InvalidRequest);
        assert_eq!(rejected.metrics.dispatched,0);
        let source="from cbpf import Box\nmodel = Box(1,2,3,name='FixtureBody')\n";
        let ordinary=runtime.run(RunRequest{source,correlation_id:None},Handler{width:1.,denied:false},NoEvents);
        assert!(ordinary.completed(),"{ordinary:?}");
        assert_eq!(ordinary.metrics.delivered,2);
    }
    let mut wrong=config.clone();wrong.guest.sha256="0".repeat(64);
    assert!(Runtime::load(&bytes,wrong).is_err());
    let mut runtime=Runtime::load(&bytes,config).unwrap();
    assert_eq!(runtime.info().max_request_bytes,256*1024);
    assert_eq!(runtime.info().max_reply_bytes,4*1024*1024);
    let first=run(&mut runtime,&good,1.,false,RunStatus::Completed);
    let changed=run(&mut runtime,&project(4),4.,false,RunStatus::Completed);
    assert_ne!(first["volumes_mm3"],changed["volumes_mm3"]);
    let missing=ProjectSource::new("model.py".into(),ENTRY.into(),vec![]).unwrap();
    let failed=run(&mut runtime,&missing,1.,false,RunStatus::GuestFailed);
    assert!(failed.to_string().contains("HubPanel"));
    run(&mut runtime,&good,1.,true,RunStatus::Denied);
    run(&mut runtime,&good,1.,false,RunStatus::Completed);
    let source=format!("{}\nmodel = make()\n",helper(1));
    let single=runtime.run(RunRequest{source:&source,correlation_id:None},Handler{width:1.,denied:false},NoEvents);
    assert!(single.completed(),"{single:?}");
    assert_eq!(single.metrics.delivered,3);
    assert_eq!(single.guest.unwrap()["volumes_mm3"],first["volumes_mm3"]);
    println!("Actual public ABI 3 project execution: negotiated callback, helper replacement, old ABIs, denial and fresh recovery; synthetic handler only");
}

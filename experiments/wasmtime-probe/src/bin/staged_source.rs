//! Dynamic caller bytes via the same checked staged host; synthetic CAD only.
use forge_wasmtime_probe::{staging::{SourcePythonHost,StagePeer},staged_box::{BoxSpec,DesktopBinding,Failure,ReopenedBox,StageCommand}};
use serde_json::{Value,json};
use std::{fs,path::Path,time::Duration};

#[derive(Default)]
struct Peer{spec:Option<BoxSpec>}
impl StagePeer for Peer{
    fn call(&mut self,cmd:StageCommand,_remaining:Duration)->Result<Vec<u8>,Failure>{
        let value=match cmd{
            StageCommand::Box(spec)=>{
                let value=json!({"created_bodies":[spec.body_name],"changed_bodies":[],"removed_bodies":[],"bodies":[spec.body_name]});
                self.spec=Some(spec);value
            },
            StageCommand::Measure=>{
                let s=self.spec.as_ref().ok_or(Failure::Sequence)?;
                json!({"body_count":1,"bodies":[{"name":s.body_name,"closed":true,"volume_mm3":s.length*s.width*s.height,
                    "bbox":{"min":s.corner,"max":[s.corner[0]+s.length,s.corner[1]+s.width,s.corner[2]+s.height]}}]})
            },
        };
        serde_json::to_vec(&value).map_err(|_|Failure::Host)
    }
}
fn main(){
    let args:Vec<_>=std::env::args_os().skip(1).collect();
    assert_eq!(args.len(),2,"module and evidence path");
    let (result,report)=std::thread::Builder::new().stack_size(32*1024*1024).spawn({
        let module=args[0].clone();
        move||{
            let mut report=json!({"result":"failed","scope":"dynamic source with checked synthetic Box peer; no real CAD or publication","cases":[]});
            let result=qualify(Path::new(&module),&mut report);
            if let Err(e)=&result{report["error"]=json!(e);}else{report["result"]=json!("passed");}
            (result,report)
        }
    }).unwrap().join().unwrap();
    fs::write(&args[1],serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    if let Err(error)=result{eprintln!("{error}");std::process::exit(1);}
}
fn qualify(module:&Path,report:&mut Value)->Result<(),String>{
    let bytes=fs::read(module).map_err(|e|e.to_string())?;
    let mut host=SourcePythonHost::new(&bytes)?;
    report["exports"]=json!(host.exports());
    report["imports"]=json!(["forge_stage.call"]);
    let binding=DesktopBinding{document_id:"staged-source-original".into(),revision:7};
    let first="from forge import Box\nmodel = Box(60,40,10,name='FixtureBody')\n";
    let second="from forge import Box\nmodel = Box(17,21,3,name='OtherBody')\n";
    let denial="from forge import Box\nfrom _forge_host import call\ntry:\n    call('document.open','{}')\nexcept RuntimeError:\n    pass\nmodel = Box(60,40,10,name='FixtureBody')\n";
    for (name,source,volume,body,expected) in [
        ("source-a",first,24000.,"FixtureBody",None),
        ("source-b",second,1071.,"OtherBody",None),
        ("syntax-error","from forge import Box\nmodel = Box(\n",0.,"",Some(Failure::Guest)),
        ("caught-denial",denial,0.,"",Some(Failure::Policy)),
        ("fresh-recovery",second,1071.,"OtherBody",None),
    ]{
        let run=host.run(source.as_bytes(),binding.clone(),Peer::default())?;
        let guest=run.guest?;
        let mut state=run.state;
        let authorized=if expected.is_none(){
            if guest["ok"]!=true||guest["bodies"]!=json!([body])||guest["volumes_mm3"][0].as_f64()!=Some(volume)
                ||state.peer_calls!=2||state.delivered!=2{return Err(format!("{name}: model result mismatch"));}
            let s=state.peer.spec.as_ref().ok_or("Missing typed spec")?;
            if s.body_name!=body||s.length*s.width*s.height!=volume{return Err("Wrong source-derived spec".into());}
            let observed=ReopenedBox{body_count:1,closed:true,body_name:body.into(),volume_mm3:volume,
                min:s.corner,max:[s.corner[0]+s.length,s.corner[1]+s.width,s.corner[2]+s.height]};
            state.policy.authorize(&binding,&observed).is_ok()
        }else{
            if state.peer_calls!=0||state.delivered!=0||state.peer.spec.is_some(){return Err(format!("{name}: mutation attempted"));}
            false
        };
        if state.policy.failure()!=expected||authorized!=expected.is_none(){
            return Err(format!("{name}: unexpected failure {:?}, authorized {authorized}",state.policy.failure()));
        }
        report["cases"].as_array_mut().unwrap().push(json!({"name":name,"authorized":authorized,"calls":state.peer_calls,
            "failure":expected.map(|x|format!("{x:?}")),"volume":volume,"fuel_used":run.fuel_used}));
        println!("Dynamic staged source verified: {name}");
    }
    for source in [vec![],vec![b' ';3],vec![0xff],vec![b'x';65537]]{
        if host.run(&source,binding.clone(),Peer::default()).is_ok(){return Err("Invalid source accepted".into());}
    }
    report["invalid_source_denied"]=json!(true);
    Ok(())
}

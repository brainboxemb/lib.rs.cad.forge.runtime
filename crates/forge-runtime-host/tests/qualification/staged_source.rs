//! Dynamic caller bytes via the same checked staged host; synthetic CAD only.
use forge_wasmtime_probe::{staging::{SourcePythonHost,StagePeer},staged_box::{BoxSpec,DesktopBinding,Failure,ReopenedBox,StageCommand}};
use serde_json::{Value,json};
use std::{collections::BTreeMap,fs,path::Path,time::{Duration,Instant}};
use forge_wasmtime_probe::{staged_parameters::Length,staged_holes::TopHole};
#[path="staged_source/named.rs"]
mod named;

#[derive(Default)]
struct Peer{spec:Option<BoxSpec>,lengths:BTreeMap<String,f64>,bad_ack:bool,holes:Vec<TopHole>}
impl StagePeer for Peer{
    fn call(&mut self,cmd:StageCommand,_remaining:Duration)->Result<Vec<u8>,Failure>{
        let value=match cmd{
            StageCommand::Box(spec)=>{
                let value=json!({"created_bodies":[spec.body_name],"changed_bodies":[],"removed_bodies":[],"bodies":[spec.body_name]});
                self.spec=Some(spec);value
            },
            StageCommand::AddLength(d)=>{
                self.lengths.insert(d.name().into(),d.value());
                json!({"name":d.name(),"unit":"mm","value":if self.bad_ack{d.value()+1.0}else{d.value()},"display_value":d.value()})
            },
            StageCommand::ParametricBox(model)=>{
                let resolve=|v:&Length|match v{
                    Length::Literal(n)=>Ok(*n),
                    Length::Reference(name)=>self.lengths.get(name).copied().ok_or(Failure::Policy),
                };
                let sizes=[resolve(&model.dimensions[0])?,resolve(&model.dimensions[1])?,resolve(&model.dimensions[2])?];
                let spec=BoxSpec{length:sizes[0],width:sizes[1],height:sizes[2],
                    corner:std::array::from_fn(|i|model.center[i]-sizes[i]/2.0),body_name:model.expected.body_name.clone()};
                if spec!=model.expected{return Err(Failure::Measurement);}
                let value=json!({"created_bodies":[spec.body_name],"changed_bodies":[],"removed_bodies":[],"bodies":[spec.body_name]});
                self.spec=Some(spec);value
            },
            StageCommand::Hole(hole)=>{
                let s=self.spec.as_ref().ok_or(Failure::Sequence)?;
                if hole.target()!=s.body_name{return Err(Failure::Policy);}
                self.holes.push(hole);
                json!({"created_bodies":[],"changed_bodies":[s.body_name],"removed_bodies":[],
                    "bodies":[s.body_name],"feature":self.holes.len()})
            },
            StageCommand::Measure=>{
                let s=self.spec.as_ref().ok_or(Failure::Sequence)?;
                // Independently evaluate cylinder plus the excess annular cone.
                let removed:f64=self.holes.iter().map(|h|{
                    let r=h.diameter()/2.0;
                    let delta=h.countersink().unwrap_or(h.diameter())/2.0-r;
                    std::f64::consts::PI*(r*r*s.height+r*delta*delta+delta.powi(3)/3.0)
                }).sum();
                json!({"body_count":1,"bodies":[{"name":s.body_name,"closed":true,"volume_mm3":s.length*s.width*s.height-removed,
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
            let mut report=json!({"result":"failed","scope":"dynamic source with checked synthetic legacy and generic named peers; no real CAD or publication","cases":[]});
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
    let started=Instant::now();
    let mut host=SourcePythonHost::new(&bytes)?;
    report["host_initialization_ms"]=json!(started.elapsed().as_millis());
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
    qualify_parameters(&mut host,&binding,report)?;
    qualify_holes(&mut host,&binding,report)?;
    named::qualify(&mut host,report)
}

fn qualify_parameters(host:&mut SourcePythonHost,binding:&DesktopBinding,report:&mut Value)->Result<(),String>{
    let source="from forge import Box\nwidth_mm = 60\nmodel = Box(width_mm,40,10,name='FixtureBody')\n";
    let unknown="from forge import Box\nfrom _forge_host import call\ntry:\n    call('solid.box','{\"length\":\"unknown_mm\",\"width\":40,\"height\":10,\"center\":[0,0,0],\"body_name\":\"FixtureBody\",\"operation\":\"new\"}')\nexcept RuntimeError:\n    pass\nmodel = Box(60,40,10,name='FixtureBody')\n";
    report["parameter_cases"]=json!([]);
    for (name,input,enabled,bad_ack,expected,calls,delivered) in [
        ("direct-reference",source,true,false,None,3,3),
        ("bad-parameter-reply",source,true,true,Some(Failure::Host),1,0),
        ("unknown-reference",unknown,true,false,Some(Failure::Policy),0,0),
        ("default-mode-denial",source,false,false,Some(Failure::Policy),0,0),
        ("parameter-fresh-recovery",source,true,false,None,3,3),
    ]{
        let peer=Peer{bad_ack,..Peer::default()};
        let run=if enabled{host.run_with_length_parameters(input.as_bytes(),binding.clone(),peer)?}
            else{host.run(input.as_bytes(),binding.clone(),peer)?};
        let guest=run.guest?;
        let mut state=run.state;
        let failure=state.policy.failure();
        if failure!=expected||state.peer_calls!=calls||state.delivered!=delivered{
            return Err(format!("{name}: failure {failure:?}, attempts {}, peer {}, delivered {}, guest {guest}",
                state.attempts,state.peer_calls,state.delivered));
        }
        let mut volume=0.;
        if expected.is_none(){
            if guest["ok"]!=true||guest["bodies"]!=json!(["FixtureBody"])
                ||guest["volumes_mm3"][0].as_f64()!=Some(24000.0)
                ||state.peer.lengths.get("width_mm")!=Some(&60.0){
                return Err(format!("{name}: wrong parameter model result {guest}"));
            }
            let spec=state.peer.spec.as_ref().ok_or("Missing synthetic parameter Box")?;
            volume=spec.length*spec.width*spec.height;
            if volume!=24000.0||spec.corner!=[-30.,-20.,-5.]{
                return Err("Wrong independently calculated geometry".into());
            }
            let reopened=ReopenedBox{body_count:1,closed:true,body_name:spec.body_name.clone(),volume_mm3:volume,
                min:spec.corner,max:[spec.corner[0]+spec.length,spec.corner[1]+spec.width,spec.corner[2]+spec.height]};
            if state.policy.authorize(binding,&reopened).err()!=Some(Failure::Policy){
                return Err("Experimental parameter mode unexpectedly permitted publication".into());
            }
        }else if state.peer.spec.is_some(){return Err(format!("{name}: unexpected Box mutation"));}
        report["parameter_cases"].as_array_mut().unwrap().push(json!({"name":name,"calls":calls,
            "delivered":delivered,"failure":failure.map(|f|format!("{f:?}")),"volume":volume,
            "publication":false,"attempts":state.attempts,"fuel_used":run.fuel_used}));
        println!("Dynamic staged length parameter verified: {name}");
    }
    Ok(())
}

fn qualify_holes(host:&mut SourcePythonHost,binding:&DesktopBinding,report:&mut Value)->Result<(),String>{
    let four=r#"from forge import Box, CountersinkHole, Vector
model = (Box(80,40,10,name='Plate')
    + CountersinkHole(d=6,countersink_d=12,direction=Vector(0,0,-1)).at(-30,-10,5)
    + CountersinkHole(d=6,countersink_d=12,direction=Vector(0,0,-1)).at(30,-10,5)
    + CountersinkHole(d=6,countersink_d=12,direction=Vector(0,0,-1)).at(-30,10,5)
    + CountersinkHole(d=6,countersink_d=12,direction=Vector(0,0,-1)).at(30,10,5))
"#;
    let simple=r#"from forge import Box, Hole, Vector
model = Box(80,40,10,name='Plate') + Hole(d=6,direction=Vector(0,0,-1)).at(0,0,5)
"#;
    let edge=r#"from forge import Box, Hole, Vector
model = Box(80,40,10,name='Plate') + Hole(d=6,direction=Vector(0,0,-1)).at(39,0,5)
"#;
    let overlap=r#"from forge import Box, Hole, Vector
model = (Box(80,40,10,name='Plate')
    + Hole(d=6,direction=Vector(0,0,-1)).at(0,0,5)
    + Hole(d=6,direction=Vector(0,0,-1)).at(2,0,5))
"#;
    report["hole_cases"]=json!([]);
    for (name,source,enabled,expected,calls,hole_count,removed) in [
        ("four-countersinks",four,true,None,6,4,504.),
        ("simple-hole",simple,true,None,3,1,90.),
        ("edge-denied",edge,true,Some(Failure::Policy),1,0,0.),
        ("overlap-denied",overlap,true,Some(Failure::Policy),2,1,0.),
        ("default-hole-denied",simple,false,Some(Failure::Policy),1,0,0.),
        ("hole-fresh-recovery",simple,true,None,3,1,90.),
    ]{
        let run=if enabled{host.run_with_top_holes(source.as_bytes(),binding.clone(),Peer::default())?}
            else{host.run(source.as_bytes(),binding.clone(),Peer::default())?};
        let guest=run.guest?;
        let mut state=run.state;
        let failure=state.policy.failure();
        if failure!=expected||state.peer_calls!=calls||state.delivered!=calls||state.policy.calls()!=calls
            ||state.peer.holes.len()!=hole_count{
            return Err(format!("{name}: failure {failure:?}, attempts {}, peer {}, delivered {}, guest {guest}",
                state.attempts,state.peer_calls,state.delivered));
        }
        let volume=if expected.is_none(){
            let volume=32000.-std::f64::consts::PI*removed;
            if guest["ok"]!=true||guest["bodies"]!=json!(["Plate"])
                ||guest["volumes_mm3"][0].as_f64().is_none_or(|v|(v-volume).abs()>1e-6){
                return Err(format!("{name}: wrong hole result {guest}"));
            }
            let reopened=ReopenedBox{body_count:1,closed:true,body_name:"Plate".into(),volume_mm3:volume,
                min:[-40.,-20.,-5.],max:[40.,20.,5.]};
            if state.policy.authorize(binding,&reopened).err()!=Some(Failure::Policy){
                return Err("Experimental hole mode unexpectedly permitted publication".into());
            }
            volume
        }else{0.};
        report["hole_cases"].as_array_mut().unwrap().push(json!({"name":name,"calls":calls,
            "delivered":state.delivered,"failure":failure.map(|f|format!("{f:?}")),"volume":volume,
            "holes":hole_count,"publication":false,"fuel_used":run.fuel_used}));
        println!("Dynamic staged top holes verified: {name}");
    }
    Ok(())
}

//! Actual frozen Forge source guest, synthetic named peer only.
//! Geometry formulas are deliberately confined to qualification.
use forge_wasmtime_probe::{named_policy::{BackendIdentity,CommandEffect,NamedCommand,BACKEND_VERSION,REGISTRY_SHA256},
    staged_box::Failure,staging::{NamedPeer,SourcePythonHost,StagePeer}};
use serde_json::{Value,json};
use std::{collections::BTreeMap,time::Duration};

#[derive(Clone,Copy,PartialEq,Eq)]
enum Fault{None,ForeignBody,Malformed,ForeignMeasure,Host,Version,BadParameter}

struct Peer{
    fault:Fault,
    bodies:BTreeMap<String,Value>,
    lengths:BTreeMap<String,f64>,
    trace:Vec<Value>,
}
impl Peer{
    fn new(fault:Fault)->Self{Self{fault,bodies:BTreeMap::new(),lengths:BTreeMap::new(),trace:vec![]}}
}
impl NamedPeer for Peer{
    fn backend_identity(&self)->BackendIdentity{
        BackendIdentity{version:if self.fault==Fault::Version{"0.54.2"}else{BACKEND_VERSION}.into(),
            registry_sha256:REGISTRY_SHA256.into()}
    }
}
impl StagePeer<NamedCommand> for Peer{
    fn call(&mut self,cmd:NamedCommand,remaining:Duration)->Result<Vec<u8>,Failure>{
        if remaining.is_zero(){return Err(Failure::Timeout);}
        let p=cmd.params();
        self.trace.push(json!({"command":cmd.name(),"params":p}));
        if self.fault==Fault::Host{return Err(Failure::Host);}
        if self.fault==Fault::Malformed{return Ok(b"{".to_vec());}
        let reply=if cmd.effect()==CommandEffect::CreateParameter{
            let name=p["name"].as_str().ok_or(Failure::Host)?;
            let value=p["expression"].as_f64().ok_or(Failure::Host)?;
            if self.lengths.insert(name.into(),value).is_some(){return Err(Failure::Host);}
            json!({"name":name,"unit":"mm","value":if self.fault==Fault::BadParameter{value+1.}else{value},"display_value":value})
        }else if cmd.effect()==CommandEffect::Measure{
            let mut rows:Vec<_>=self.bodies.values().cloned().collect();
            if self.fault==Fault::ForeignMeasure{
                rows[0]["name"]=json!("Foreign");
            }
            json!({"body_count":rows.len(),"bodies":rows})
        }else{
            let name=p["body_name"].as_str().ok_or(Failure::Host)?;
            let n=|key:&str|p[key].as_f64().or_else(||p[key].as_str().and_then(|name|self.lengths.get(name).copied())).ok_or(Failure::Host);
            let xyz=|key:&str|->Result<[f64;3],Failure>{
                let a=p[key].as_array().ok_or(Failure::Host)?;
                if a.len()!=3{return Err(Failure::Host);}
                Ok([a[0].as_f64().ok_or(Failure::Host)?,a[1].as_f64().ok_or(Failure::Host)?,a[2].as_f64().ok_or(Failure::Host)?])
            };
            let (volume,min,max):(f64,[f64;3],[f64;3])=match cmd.name(){
                "solid.box"=>{
                    let dims=[n("length")?,n("width")?,n("height")?];
                    let min=if p.get("corner").is_some(){xyz("corner")?}else{
                        let center=xyz("center")?;
                        std::array::from_fn(|i|center[i]-dims[i]/2.)
                    };
                    (dims.iter().product::<f64>(),min,std::array::from_fn(|i|min[i]+dims[i]))
                },
                "solid.sphere"=>{
                    let r=n("radius")?;
                    let c=xyz("center")?;
                    (4./3.*std::f64::consts::PI*r.powi(3),
                        std::array::from_fn(|i|c[i]-r),std::array::from_fn(|i|c[i]+r))
                },
                _=>return Err(Failure::Policy),
            };
            self.bodies.insert(name.into(),json!({"name":name,"closed":true,"volume_mm3":volume,
                "bbox":{"min":min,"max":max}}));
            let mut names:Vec<_>=self.bodies.keys().cloned().collect();
            if self.fault==Fault::ForeignBody{names.push("Foreign".into());}
            json!({"created_bodies":[name],"changed_bodies":[],"removed_bodies":[],"bodies":names})
        };
        serde_json::to_vec(&reply).map_err(|_|Failure::Host)
    }
}

pub(super) fn qualify(host:&mut SourcePythonHost,report:&mut Value)->Result<(),String>{
    let box_source="from forge import Box\nmodel = Box(60,40,10,name='FixtureBody')\n";
    let sphere_source="from forge import Sphere\nmodel = Sphere(r=5,name='RoundBody').move(x=12,y=-3,z=7)\n";
    let denial="from forge import Box\nfrom _forge_host import call\ntry:\n    call('document.open','{}')\nexcept RuntimeError:\n    pass\nmodel = Box(60,40,10,name='FixtureBody')\n";
    let duplicate=r#"from forge import Sphere
from _forge_host import call
try:
    call('solid.sphere','{"radius":3,"radius":4,"center":[0,0,0],"body_name":"RoundBody","operation":"new"}')
except RuntimeError:
    pass
model = Sphere(r=5,name='RoundBody')
"#;
    let sphere_volume=4./3.*std::f64::consts::PI*125.;
    let box_params=json!({"length":60,"width":40,"height":10,"corner":[-30,-20,-5],"body_name":"FixtureBody","operation":"new"});
    let sphere_params=json!({"radius":5,"center":[12,-3,7],"body_name":"RoundBody","operation":"new"});
    report["named_cases"]=json!([]);
    for (name,source,fault,expected,calls,delivered,body,volume,command,params) in [
        ("named-box",box_source,Fault::None,None,2,2,"FixtureBody",24000.,"solid.box",&box_params),
        ("named-sphere",sphere_source,Fault::None,None,2,2,"RoundBody",sphere_volume,"solid.sphere",&sphere_params),
        ("named-denied",denial,Fault::None,Some(Failure::Policy),0,0,"",0.,"",&Value::Null),
        ("named-duplicate",duplicate,Fault::None,Some(Failure::Policy),0,0,"",0.,"",&Value::Null),
        ("named-foreign-body",box_source,Fault::ForeignBody,Some(Failure::Host),1,0,"",0.,"solid.box",&box_params),
        ("named-malformed-reply",sphere_source,Fault::Malformed,Some(Failure::Host),1,0,"",0.,"solid.sphere",&sphere_params),
        ("named-foreign-measure",sphere_source,Fault::ForeignMeasure,Some(Failure::Host),2,1,"",0.,"solid.sphere",&sphere_params),
        ("named-host-failure",box_source,Fault::Host,Some(Failure::Host),1,0,"",0.,"solid.box",&box_params),
        ("named-fresh-recovery",sphere_source,Fault::None,None,2,2,"RoundBody",sphere_volume,"solid.sphere",&sphere_params),
    ]{
        let run=host.run_named(source.as_bytes(),Peer::new(fault))?;
        let guest=run.guest?;
        let state=run.state;
        let success=expected.is_none();
        if state.policy.failure()!=expected||state.policy.finished()!=success
            ||state.peer_calls!=calls||state.delivered!=delivered||state.policy.calls()!=calls
            ||state.peer.trace.len()!=calls||guest["ok"]!=success{
            return Err(format!("{name}: unexpected outcome {:?}, calls {}, delivered {}, guest {guest}",
                state.policy.failure(),state.peer_calls,state.delivered));
        }
        // Compare numeric JSON values independent of integer/float spelling.
        if calls>0 && (state.peer.trace[0]["command"]!=command
            || !same_json(&state.peer.trace[0]["params"],params)){
            return Err(format!("{name}: unexpected command trace {:?}",state.peer.trace));
        }
        if calls==2 && state.peer.trace[1]!=json!({"command":"inspect.measure","params":{}}){
            return Err(format!("{name}: unexpected measurement trace"));
        }
        if success{
            let measured=guest["volumes_mm3"][0].as_f64().ok_or("Missing volume")?;
            if guest["bodies"]!=json!([body])||guest["native_calls"]!=1
                ||(measured-volume).abs()>1e-8||!state.policy.bodies().contains(body){
                return Err(format!("{name}: independent fixture mismatch {guest}"));
            }
            let bbox=&state.peer.bodies[body]["bbox"];
            let expected_bbox=if command=="solid.box"{json!({"min":[-30,-20,-5],"max":[30,20,5]})}
                else{json!({"min":[7,-8,2],"max":[17,2,12]})};
            if !same_json(bbox,&expected_bbox){return Err(format!("{name}: fixture bounds mismatch"));}
        }
        report["named_cases"].as_array_mut().unwrap().push(json!({"name":name,
            "failure":expected.map(|f|format!("{f:?}")),"finished":state.policy.finished(),
            "calls":state.peer_calls,"delivered":state.delivered,"trace":state.peer.trace,
            "guest":guest,"publication":false,"fuel_used":run.fuel_used}));
        println!("Generic named source verified: {name}");
    }
    // Multiple independent authored roots share the very same transaction.
    let mixed="from forge import Box, Sphere\nplate = Box(60,40,10,name='FixtureBody')\nball = Sphere(r=5,name='RoundBody').move(x=80,y=-3,z=7)\n";
    let run=host.run_named(mixed.as_bytes(),Peer::new(Fault::None))?;
    let guest=run.guest?;
    let state=run.state;
    let mut moved=sphere_params.clone();
    moved["center"]=json!([80,-3,7]);
    let expected_trace=json!([
        {"command":"solid.box","params":box_params},
        {"command":"solid.sphere","params":moved},
        {"command":"inspect.measure","params":{}},
    ]);
    if state.policy.failure().is_some()||!state.policy.finished()
        ||state.peer_calls!=3||state.delivered!=3||state.policy.calls()!=3
        ||!same_json(&json!(state.peer.trace),&expected_trace)
        ||guest["ok"]!=true||guest["bodies"]!=json!(["FixtureBody","RoundBody"])
        ||guest["native_calls"]!=2||state.policy.bodies().len()!=2
        ||guest["volumes_mm3"][0].as_f64()!=Some(24000.)
        ||guest["volumes_mm3"][1].as_f64().is_none_or(|v|(v-sphere_volume).abs()>1e-8){
        return Err(format!("named-mixed: unexpected guest {guest}, trace {:?}",state.peer.trace));
    }
    report["named_cases"].as_array_mut().unwrap().push(json!({"name":"named-mixed",
        "failure":null,"finished":state.policy.finished(),"calls":state.peer_calls,
        "delivered":state.delivered,"trace":state.peer.trace,"guest":guest,
        "publication":false,"fuel_used":run.fuel_used}));
    println!("Generic named source verified: named-mixed");
    if host.run_named(box_source.as_bytes(),Peer::new(Fault::Version)).is_ok(){
        return Err("Mismatched backend accepted".into());
    }
    report["named_backend_mismatch_denied"]=json!(true);
    qualify_lengths(host,report)
}

fn qualify_lengths(host:&mut SourcePythonHost,report:&mut Value)->Result<(),String>{
    let source="from forge import Box, Sphere\nsize_mm = 5\nplate = Box(size_mm,40,10,name='FixtureBody')\nball = Sphere(r=size_mm,name='RoundBody').move(x=80,y=-3,z=7)\n";
    let unknown=r#"from forge import Sphere
from _forge_host import call
try:
    call('solid.sphere','{"radius":"missing_mm","center":[0,0,0],"body_name":"RoundBody","operation":"new"}')
except RuntimeError:
    pass
model = Sphere(r=5,name='RoundBody')
"#;
    let expression=r#"from forge import Sphere
from _forge_host import call
call('parameters.add','{"name":"size_mm","expression":5,"unit":"mm"}')
try:
    call('solid.sphere','{"radius":"size_mm*2","center":[0,0,0],"body_name":"RoundBody","operation":"new"}')
except RuntimeError:
    pass
model = Sphere(r=5,name='RoundBody')
"#;
    let declaration=json!({"command":"parameters.add","params":{"name":"size_mm","expression":5,"unit":"mm"}});
    let trace=json!([
        declaration,
        {"command":"solid.box","params":{"length":"size_mm","width":40,"height":10,"center":[0,0,0],"body_name":"FixtureBody","operation":"new"}},
        {"command":"solid.sphere","params":{"radius":"size_mm","center":[80,-3,7],"body_name":"RoundBody","operation":"new"}},
        {"command":"inspect.measure","params":{}},
    ]);
    let volume=4./3.*std::f64::consts::PI*125.;
    for (name,input,fault,expected,calls,delivered,parameters) in [
        ("named-length-mixed",source,Fault::None,None,4,4,1),
        ("named-length-bad-ack",source,Fault::BadParameter,Some(Failure::Host),1,0,0),
        ("named-length-unknown",unknown,Fault::None,Some(Failure::Policy),0,0,0),
        ("named-length-expression",expression,Fault::None,Some(Failure::Policy),1,1,1),
        ("named-length-recovery",source,Fault::None,None,4,4,1),
    ]{
        let run=host.run_named(input.as_bytes(),Peer::new(fault))?;
        let guest=run.guest?;
        let state=run.state;
        let success=expected.is_none();
        let wanted=Value::Array(trace.as_array().unwrap()[..calls].to_vec());
        if state.policy.failure()!=expected||state.policy.finished()!=success
            ||state.peer_calls!=calls||state.delivered!=delivered||state.policy.calls()!=calls
            ||state.policy.parameter_count()!=parameters||guest["ok"]!=success
            ||!same_json(&json!(state.peer.trace),&wanted){
            return Err(format!("{name}: failure {:?}, parameters {}, guest {guest}, trace {:?}",state.policy.failure(),state.policy.parameter_count(),state.peer.trace));
        }
        if success{
            if guest["bodies"]!=json!(["FixtureBody","RoundBody"])||guest["native_calls"]!=3
                ||guest["volumes_mm3"][0].as_f64()!=Some(2000.)
                ||guest["volumes_mm3"][1].as_f64().is_none_or(|v|(v-volume).abs()>1e-8)
                ||state.peer.lengths.get("size_mm")!=Some(&5.)
                ||!same_json(&state.peer.bodies["FixtureBody"]["bbox"],&json!({"min":[-2.5,-20,-5],"max":[2.5,20,5]}))
                ||!same_json(&state.peer.bodies["RoundBody"]["bbox"],&json!({"min":[75,-8,2],"max":[85,2,12]})){
                return Err(format!("{name}: synthetic independent geometry mismatch {guest}"));
            }
        }else if !state.peer.bodies.is_empty(){return Err(format!("{name}: unexpected body mutation"));}
        report["named_cases"].as_array_mut().unwrap().push(json!({"name":name,
            "failure":expected.map(|f|format!("{f:?}")),"finished":state.policy.finished(),
            "calls":state.peer_calls,"delivered":state.delivered,"trace":state.peer.trace,
            "guest":guest,"publication":false,"parameter_count":parameters,"fuel_used":run.fuel_used}));
        println!("Generic named source verified: {name}");
    }
    Ok(())
}

fn same_json(a:&Value,b:&Value)->bool{
    match(a,b){
        (Value::Number(a),Value::Number(b))=>a.as_f64()==b.as_f64(),
        (Value::Array(a),Value::Array(b))=>a.len()==b.len()&&a.iter().zip(b).all(|(a,b)|same_json(a,b)),
        (Value::Object(a),Value::Object(b))=>a.len()==b.len()&&a.iter().all(|(k,v)|b.get(k).is_some_and(|x|same_json(v,x))),
        _=>a==b,
    }
}

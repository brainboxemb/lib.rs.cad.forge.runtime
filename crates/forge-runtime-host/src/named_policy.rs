//! Experimental named policy for a private, initially empty staged document.
//! No geometry implementation, native I/O, or publication authority.
use crate::named_callback::{INPUT_MAX,NAME_MAX,OUTPUT_MAX};
use crate::staged_contract::{strict_object,Failure};
use serde_json::{Map,Value};
use std::{collections::BTreeSet,time::{Duration,Instant}};

pub const BACKEND_VERSION:&str="0.54.1";
pub const REGISTRY_SHA256:&str="1883398767850a3cfd8c38bae09bff0e0b8bc5ab0efea8e1d418f2f71f79ea57";
pub const REFERENCE_REVISION:&str="b5633d4c4b6efdb476801b701d3f27d3c0b98a69";
const MAX_BODIES:usize=8;
const MAX_CALLS:usize=MAX_BODIES+1;
const MAX_TOTAL:usize=128*1024;
const MAX_CALL:Duration=Duration::from_secs(5);
const MAX_RUN:Duration=Duration::from_secs(15);
const MAX_DIM:f64=1000.0;
const MAX_COORD:f64=10000.0;

/// The trusted adapter provides this from its checked backend, not guest data.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct BackendIdentity{
    pub version:String,
    pub registry_sha256:String,
}

/// A named command approved by the host. Constructed only by the policy.
#[derive(Debug)]
pub struct NamedCommand{
    name:String,
    params:Value,
}
impl NamedCommand{
    pub fn name(&self)->&str{&self.name}
    pub fn params(&self)->&Value{&self.params}
}

enum Pending{Create(String),Measure}

/// Shared lifecycle for all granted new-body commands. No shape modes.
pub struct NamedTransaction{
    owned:BTreeSet<String>,
    pending:Option<Pending>,
    started:Instant,
    call_started:Option<Instant>,
    failure:Option<Failure>,
    measured:bool,
    finished:bool,
    bytes:usize,
    calls:usize,
}
impl NamedTransaction{
    pub(crate) fn new(identity:BackendIdentity)->Result<Self,Failure>{
        if identity.version!=BACKEND_VERSION||identity.registry_sha256!=REGISTRY_SHA256{
            return Err(Failure::Policy);
        }
        Ok(Self{owned:BTreeSet::new(),pending:None,started:Instant::now(),call_started:None,
            failure:None,measured:false,finished:false,bytes:0,calls:0})
    }

    pub fn failure(&self)->Option<Failure>{self.failure}
    pub fn finished(&self)->bool{self.finished&&self.failure.is_none()}
    pub fn bodies(&self)->&BTreeSet<String>{&self.owned}
    pub fn calls(&self)->usize{self.calls}

    pub(crate) fn begin(&mut self,name:&str,raw:&[u8])->Result<(NamedCommand,Duration),Failure>{
        self.check_time()?;
        if self.pending.is_some()||self.measured||self.finished{return self.fail(Failure::Sequence);}
        if self.calls>=MAX_CALLS||raw.len()>INPUT_MAX as usize||name.len()>NAME_MAX as usize{
            return self.fail(Failure::Quota);
        }
        self.charge(name.len()+raw.len())?;
        let Some(params)=strict_object(raw) else{return self.fail(Failure::Policy);};
        let pending=if name=="inspect.measure"{
            if !params.is_empty()||self.owned.is_empty(){return self.fail(Failure::Policy);}
            Pending::Measure
        }else{
            if self.owned.len()>=MAX_BODIES{return self.fail(Failure::Quota);}
            let Some(body)=creation(name,&params) else{return self.fail(Failure::Policy);};
            if self.owned.contains(body){return self.fail(Failure::Policy);}
            Pending::Create(body.to_owned())
        };
        self.pending=Some(pending);
        self.calls+=1;
        self.call_started=Some(Instant::now());
        Ok((NamedCommand{name:name.into(),params:Value::Object(params)},
            MAX_CALL.min(MAX_RUN.saturating_sub(self.started.elapsed()))))
    }

    /// The peer returns a strict normalized result from the isolated document.
    /// Ownership transitions are checked independently of geometry formulas.
    pub(crate) fn complete(&mut self,raw:Result<&[u8],Failure>)->Result<(),Failure>{
        self.check_time()?;
        let Some(pending)=self.pending.take() else{return self.fail(Failure::Sequence);};
        let raw=match raw{Ok(raw)=>raw,Err(reason)=>return self.fail(reason)};
        if raw.len()>OUTPUT_MAX as usize{return self.fail(Failure::Quota);}
        self.charge(raw.len())?;
        let Some(reply)=strict_object(raw) else{return self.fail(Failure::Host);};
        match pending{
            Pending::Create(body)=>{
                let mut expected=self.owned.clone();
                expected.insert(body.clone());
                if !creation_reply(&reply,&expected,&body){return self.fail(Failure::Host);}
                self.owned=expected;
            },
            Pending::Measure=>{
                if !measurement_reply(&reply,&self.owned){return self.fail(Failure::Host);}
                self.measured=true;
            },
        }
        self.call_started=None;
        Ok(())
    }

    pub(crate) fn engine_finished(&mut self,successful:bool)->Result<(),Failure>{
        self.check_time()?;
        if !successful{return self.fail(Failure::Guest);}
        if self.pending.is_some()||!self.measured||self.finished{return self.fail(Failure::Sequence);}
        self.finished=true;
        Ok(())
    }

    pub(crate) fn abort(&mut self,reason:Failure){
        if self.failure.is_none(){self.failure=Some(reason);}
    }

    fn check_time(&mut self)->Result<(),Failure>{
        if let Some(reason)=self.failure{return Err(reason);}
        if self.started.elapsed()>=MAX_RUN||self.call_started.is_some_and(|t|t.elapsed()>=MAX_CALL){
            return self.fail(Failure::Timeout);
        }
        Ok(())
    }

    fn charge(&mut self,amount:usize)->Result<(),Failure>{
        match self.bytes.checked_add(amount).filter(|n|*n<=MAX_TOTAL){
            Some(n)=>{self.bytes=n;Ok(())},
            None=>self.fail(Failure::Quota),
        }
    }

    fn fail<T>(&mut self,reason:Failure)->Result<T,Failure>{
        self.abort(reason);
        Err(self.failure.expect("latched failure"))
    }
}

// Restricted reviewed field contracts derived from the exact 0.54.1 schemas.
// Adding a new literal primitive requires a field entry, not a transaction mode.
#[derive(Clone,Copy)]
enum Field{Length,Point}
const BOX_CORNER:&[(&str,Field)]=&[("length",Field::Length),("width",Field::Length),
    ("height",Field::Length),("corner",Field::Point)];
const BOX_CENTER:&[(&str,Field)]=&[("length",Field::Length),("width",Field::Length),
    ("height",Field::Length),("center",Field::Point)];
const SPHERE:&[(&str,Field)]=&[("radius",Field::Length),("center",Field::Point)];
const CREATION_RULES:&[(&str,&[(&str,Field)])]=&[
    ("solid.box",BOX_CORNER),("solid.box",BOX_CENTER),("solid.sphere",SPHERE),
];

fn creation<'a>(name:&str,params:&'a Map<String,Value>)->Option<&'a str>{
    if params.get("operation")?.as_str()? != "new"{return None;}
    let body=params.get("body_name")?.as_str()?;
    if !valid_name(body){return None;}
    CREATION_RULES.iter().any(|(command,fields)| *command==name
        &&params.len()==fields.len()+2&&fields.iter().all(|(key,kind)|{
            params.get(*key).is_some_and(|v|match kind{
                Field::Length=>v.as_f64().is_some_and(|n|n.is_finite()&&n>0.0&&n<=MAX_DIM),
                Field::Point=>point(v).is_some_and(|p|p.iter().all(|n|n.abs()<=MAX_COORD)),
            })
        })).then_some(body)
}

fn valid_name(name:&str)->bool{
    !name.is_empty()&&name.len()<=64&&name.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_')
}

fn point(value:&Value)->Option<[f64;3]>{
    let values=value.as_array()?;
    if values.len()!=3{return None;}
    let p=[values[0].as_f64()?,values[1].as_f64()?,values[2].as_f64()?];
    p.iter().all(|n|n.is_finite()).then_some(p)
}

fn names(value:&Value)->Option<BTreeSet<String>>{
    let rows=value.as_array()?;
    if rows.len()>MAX_BODIES{return None;}
    let mut set=BTreeSet::new();
    for row in rows{
        let name=row.as_str()?;
        if !valid_name(name)||!set.insert(name.to_owned()){return None;}
    }
    Some(set)
}

fn creation_reply(reply:&Map<String,Value>,expected:&BTreeSet<String>,created:&str)->bool{
    // Normalized peer contract: the four actual body inventories, no hidden actions.
    reply.len()==4&&reply.get("bodies").and_then(names).as_ref()==Some(expected)
        &&reply.get("created_bodies").and_then(names)==Some(BTreeSet::from([created.to_owned()]))
        &&reply.get("changed_bodies").and_then(names).is_some_and(|s|s.is_empty())
        &&reply.get("removed_bodies").and_then(names).is_some_and(|s|s.is_empty())
}

fn measurement_reply(reply:&Map<String,Value>,owned:&BTreeSet<String>)->bool{
    // Normalized peer contract: body identity and finite closed measurements.
    // These are NOT independent geometry/reopen evidence for publication.
    if reply.len()!=2||reply.get("body_count").and_then(Value::as_u64)!=Some(owned.len() as u64){
        return false;
    }
    let Some(rows)=reply.get("bodies").and_then(Value::as_array) else{return false;};
    if rows.len()!=owned.len(){return false;}
    let mut observed=BTreeSet::new();
    for row in rows{
        let Some(row)=row.as_object() else{return false;};
        let Some(name)=row.get("name").and_then(Value::as_str) else{return false;};
        let Some(bbox)=row.get("bbox").and_then(Value::as_object) else{return false;};
        let (Some(min),Some(max))=(bbox.get("min").and_then(point),bbox.get("max").and_then(point)) else{return false;};
        if row.len()!=4||bbox.len()!=2||!owned.contains(name)||!observed.insert(name.to_owned())
            ||row.get("closed").and_then(Value::as_bool)!=Some(true)
            ||!row.get("volume_mm3").and_then(Value::as_f64).is_some_and(|n|n.is_finite()&&n>0.0)
            ||!(0..3).all(|i|min[i]<=max[i]){return false;}
    }
    &observed==owned
}

#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    const BOX:&[u8]=br#"{"length":60,"width":40,"height":10,"corner":[-30,-20,-5],"body_name":"BoxBody","operation":"new"}"#;
    const SPHERE:&[u8]=br#"{"radius":3,"center":[0,0,0],"body_name":"Round","operation":"new"}"#;

    fn identity()->BackendIdentity{BackendIdentity{version:BACKEND_VERSION.into(),registry_sha256:REGISTRY_SHA256.into()}}
    fn transaction()->NamedTransaction{NamedTransaction::new(identity()).unwrap()}
    fn response(body:&str,bodies:&[&str])->Vec<u8>{
        serde_json::to_vec(&json!({"created_bodies":[body],"changed_bodies":[],"removed_bodies":[],"bodies":bodies})).unwrap()
    }
    fn measure(bodies:&[&str])->Vec<u8>{
        let rows:Vec<_>=bodies.iter().map(|name|json!({"name":name,"closed":true,"volume_mm3":1,
            "bbox":{"min":[0,0,0],"max":[1,1,1]}})).collect();
        serde_json::to_vec(&json!({"body_count":rows.len(),"bodies":rows})).unwrap()
    }

    #[test]
    fn same_policy_tracks_multiple_primitives_without_geometry(){
        let mut t=transaction();
        let (cmd,_)=t.begin("solid.box",BOX).unwrap();
        assert_eq!(cmd.name(),"solid.box");
        t.complete(Ok(&response("BoxBody",&["BoxBody"]))).unwrap();
        let (cmd,_)=t.begin("solid.sphere",SPHERE).unwrap();
        assert_eq!(cmd.params()["radius"],3);
        t.complete(Ok(&response("Round",&["Round","BoxBody"]))).unwrap();
        t.begin("inspect.measure",b"{}").unwrap();
        t.complete(Ok(&measure(&["BoxBody","Round"]))).unwrap();
        t.engine_finished(true).unwrap();
        assert!(t.finished());
        assert_eq!(t.calls(),3);
        assert_eq!(t.bodies().len(),2);
    }

    #[test]
    fn exact_version_and_registry_required(){
        assert!(matches!(NamedTransaction::new(BackendIdentity{version:"0.54.2".into(),..identity()}),Err(Failure::Policy)));
        assert!(matches!(NamedTransaction::new(BackendIdentity{registry_sha256:"unknown".into(),..identity()}),Err(Failure::Policy)));
    }

    #[test]
    fn rejects_unknown_commands_and_invalid_fields_before_peer(){
        let invalid=[
            ("document.open",b"{}" as &[u8]),("solid.hole",b"{}"),("Solid.box",BOX),
            ("solid.sphere",br#"{"radius":"3 mm","center":[0,0,0],"body_name":"Round","operation":"new"}"#),
            ("solid.sphere",br#"{"radius":3,"r\u0061dius":4,"center":[0,0,0],"body_name":"Round","operation":"new"}"#),
            ("solid.sphere",br#"{"radius":3,"center":[0,0,0],"body_name":"Round","operation":"cut"}"#),
            ("solid.sphere",br#"{"radius":3,"center":[0,0,0],"body_name":"Round","operation":"new","targets":["*"]}"#),
            ("solid.sphere",br#"{"radius":-1,"center":[0,0,0],"body_name":"Round","operation":"new"}"#),
            ("solid.sphere",br#"{"radius":3,"center":[0,0,10001],"body_name":"Round","operation":"new"}"#),
            ("solid.sphere",br#"{"radius":3,"center":[0,0,0],"body_name":"../Round","operation":"new"}"#),
            ("inspect.measure",b"{}"),
        ];
        for (name,raw) in invalid{
            let mut t=transaction();
            assert!(matches!(t.begin(name,raw),Err(Failure::Policy)),"{name}");
            assert!(matches!(t.begin("solid.box",BOX),Err(Failure::Policy)));
            assert_eq!(t.calls(),0);
            assert!(!t.finished());
        }
    }

    #[test]
    fn foreign_duplicate_or_incomplete_replies_latch(){
        for raw in [response("BoxBody",&["BoxBody","Foreign"]),response("BoxBody",&["BoxBody","BoxBody"]),
            response("Foreign",&["BoxBody"]),b"{}".to_vec(),b"{".to_vec()]{
            let mut t=transaction();
            t.begin("solid.box",BOX).unwrap();
            assert_eq!(t.complete(Ok(&raw)),Err(Failure::Host));
            assert!(t.bodies().is_empty());
            assert_eq!(t.engine_finished(true),Err(Failure::Host));
        }
        let mut t=transaction();
        t.begin("solid.box",BOX).unwrap();
        t.complete(Ok(&response("BoxBody",&["BoxBody"]))).unwrap();
        t.begin("inspect.measure",b"{}").unwrap();
        assert_eq!(t.complete(Ok(&measure(&["Foreign"]))),Err(Failure::Host));
    }

    #[test]
    fn sequence_and_failure_cannot_be_forgiven(){
        let mut t=transaction();
        assert_eq!(t.engine_finished(true),Err(Failure::Sequence));
        let mut t=transaction();
        t.begin("solid.box",BOX).unwrap();
        t.complete(Ok(&response("BoxBody",&["BoxBody"]))).unwrap();
        assert!(matches!(t.begin("solid.box",BOX),Err(Failure::Policy)));
        assert_eq!(t.engine_finished(true),Err(Failure::Policy));
        let mut t=transaction();
        t.begin("solid.sphere",SPHERE).unwrap();
        assert_eq!(t.complete(Err(Failure::Host)),Err(Failure::Host));
        assert!(matches!(t.begin("solid.box",BOX),Err(Failure::Host)));
    }

    #[test]
    fn quotas_and_deadlines_are_checked_before_and_after_peer(){
        let mut t=transaction();
        t.bytes=MAX_TOTAL;
        assert!(matches!(t.begin("solid.box",BOX),Err(Failure::Quota)));
        let mut t=transaction();
        t.started=Instant::now()-MAX_RUN;
        assert!(matches!(t.begin("solid.box",BOX),Err(Failure::Timeout)));
        let mut t=transaction();
        t.begin("solid.box",BOX).unwrap();
        t.call_started=Some(Instant::now()-MAX_CALL);
        assert_eq!(t.complete(Ok(&response("BoxBody",&["BoxBody"]))),Err(Failure::Timeout));
        let mut t=transaction();
        t.begin("solid.box",BOX).unwrap();
        assert_eq!(t.complete(Ok(&vec![0;OUTPUT_MAX as usize+1])),Err(Failure::Quota));
        let mut t=transaction();
        t.calls=MAX_CALLS;
        assert!(matches!(t.begin("solid.box",BOX),Err(Failure::Quota)));
    }
}

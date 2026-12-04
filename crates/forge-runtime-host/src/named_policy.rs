//! Experimental named policy for a private, initially empty staged document.
//! No geometry implementation, native I/O, or publication authority.
use crate::named_callback::{INPUT_MAX,NAME_MAX,OUTPUT_MAX};
use crate::staged_contract::{strict_object,Failure,MAX_DIM,MAX_COORD};
use crate::staged_length::{LengthDeclaration,ParameterTable,MAX_PARAMETERS};
use serde_json::{Map,Value};
use std::{collections::BTreeSet,time::{Duration,Instant}};

pub const BACKEND_VERSION:&str="0.54.1";
pub const REGISTRY_SHA256:&str="1883398767850a3cfd8c38bae09bff0e0b8bc5ab0efea8e1d418f2f71f79ea57";
pub const REFERENCE_REVISION:&str="b5633d4c4b6efdb476801b701d3f27d3c0b98a69";
const MANIFEST:&str=include_str!("../contracts/solidcraft-0.54.1.json");
const MAX_BODIES:usize=8;
const MAX_MUTATIONS:usize=8;
const MAX_CALLS:usize=MAX_PARAMETERS+MAX_BODIES+MAX_MUTATIONS+1;
const MAX_TOTAL:usize=128*1024;
const MAX_CALL:Duration=Duration::from_secs(5);
const MAX_RUN:Duration=Duration::from_secs(15);

/// The trusted adapter provides this from its checked backend, not guest data.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct BackendIdentity{
    pub version:String,
    pub registry_sha256:String,
}

/// Reviewed effect class for peer-side result normalization, not a shape kind.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum CommandEffect{CreateBody,ModifyBody,ConsumeTool,Measure,CreateParameter}

/// A named command approved by the host. Constructed only by the policy.
#[derive(Debug)]
pub struct NamedCommand{
    name:String,
    params:Value,
    effect:CommandEffect,
}
impl NamedCommand{
    pub fn name(&self)->&str{&self.name}
    pub fn params(&self)->&Value{&self.params}
    pub fn effect(&self)->CommandEffect{self.effect}
}

enum Pending{Create(String),Modify{target:String,tool:Option<String>},Measure,Parameter(LengthDeclaration)}

/// Shared lifecycle for all granted new-body commands. No shape modes.
pub struct NamedTransaction{
    registry:Map<String,Value>,
    owned:BTreeSet<String>,
    parameters:ParameterTable,
    created:BTreeSet<String>,
    mutations:usize,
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
        let registry=parse_registry(MANIFEST.as_bytes()).ok_or(Failure::Policy)?;
        Ok(Self{registry,owned:BTreeSet::new(),parameters:ParameterTable::default(),created:BTreeSet::new(),mutations:0,pending:None,started:Instant::now(),call_started:None,
            failure:None,measured:false,finished:false,bytes:0,calls:0})
    }

    pub fn failure(&self)->Option<Failure>{self.failure}
    pub fn finished(&self)->bool{self.finished&&self.failure.is_none()}
    pub fn bodies(&self)->&BTreeSet<String>{&self.owned}
    pub fn calls(&self)->usize{self.calls}
    pub fn parameter_count(&self)->usize{self.parameters.len()}

    pub(crate) fn begin(&mut self,name:&str,raw:&[u8])->Result<(NamedCommand,Duration),Failure>{
        self.check_time()?;
        if self.pending.is_some()||self.measured||self.finished{return self.fail(Failure::Sequence);}
        if self.calls>=MAX_CALLS||raw.len()>INPUT_MAX as usize||name.len()>NAME_MAX as usize{
            return self.fail(Failure::Quota);
        }
        self.charge(name.len()+raw.len())?;
        let Some(params)=strict_object(raw) else{return self.fail(Failure::Policy);};
        let Some(grant)=self.registry.get(name) else{return self.fail(Failure::Policy);};
        let pending=if grant["effect"]=="measure"{
            if !params.is_empty()||self.owned.is_empty(){return self.fail(Failure::Policy);}
            Pending::Measure
        }else if grant["effect"]=="create_parameter"{
            if !self.owned.is_empty(){return self.fail(Failure::Sequence);}
            match self.parameters.prepare(raw){
                Ok(declaration)=>Pending::Parameter(declaration),
                Err(reason)=>return self.fail(reason),
            }
        }else if grant["effect"]=="consume_tool"{
            if self.mutations>=MAX_MUTATIONS{return self.fail(Failure::Quota);}
            let Some((target,tool))=consume_tool(&params,&self.owned) else{return self.fail(Failure::Policy);};
            Pending::Modify{target:target.into(),tool:Some(tool.into())}
        }else if params.get("operation").and_then(Value::as_str)==Some("new"){
            if self.created.len()>=MAX_BODIES{return self.fail(Failure::Quota);}
            let Some(body)=creation(grant,&params,&self.parameters) else{return self.fail(Failure::Policy);};
            if self.created.contains(body){return self.fail(Failure::Policy);}
            Pending::Create(body.to_owned())
        }else{
            if self.mutations>=MAX_MUTATIONS{return self.fail(Failure::Quota);}
            let Some(target)=mutation(grant,&params,&self.parameters,&self.owned) else{return self.fail(Failure::Policy);};
            Pending::Modify{target:target.into(),tool:None}
        };
        let effect=match &pending{
            Pending::Create(_)=>CommandEffect::CreateBody,
            Pending::Modify{tool:None,..}=>CommandEffect::ModifyBody,
            Pending::Modify{tool:Some(_),..}=>CommandEffect::ConsumeTool,
            Pending::Measure=>CommandEffect::Measure,
            Pending::Parameter(_)=>CommandEffect::CreateParameter,
        };
        self.pending=Some(pending);
        self.calls+=1;
        self.call_started=Some(Instant::now());
        Ok((NamedCommand{name:name.into(),params:Value::Object(params),effect},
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
            Pending::Parameter(declaration)=>{
                if let Err(reason)=self.parameters.confirm(declaration,raw){return self.fail(reason);}
            },
            Pending::Create(body)=>{
                let mut expected=self.owned.clone();
                expected.insert(body.clone());
                if !inventory_reply(&reply,&expected,&[&body],&[],&[]){return self.fail(Failure::Host);}
                self.owned=expected;
                self.created.insert(body);
            },
            Pending::Modify{target,tool}=>{
                let mut expected=self.owned.clone();
                let removed:Vec<&str>=tool.as_deref().into_iter().collect();
                if let Some(tool)=&tool{expected.remove(tool);}
                if !inventory_reply(&reply,&expected,&[],&[&target],&removed){return self.fail(Failure::Host);}
                self.owned=expected;
                self.mutations+=1;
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

// The registry is trusted build data, never supplied by a guest. Only these
// explicit supported effect/field kinds can be interpreted. The CI gate checks
// the pinned native schema records; unknown constructs fail closed here.
fn parse_registry(raw:&[u8])->Option<Map<String,Value>>{
    let mut root=strict_object(raw)?;
    if root.len()!=5||root.get("schema")?.as_u64()!=Some(1)
        ||root.get("backend_version")?.as_str()!=Some(BACKEND_VERSION)
        ||root.get("registry_sha256")?.as_str()!=Some(REGISTRY_SHA256)
        ||root.get("reference_revision")?.as_str()!=Some(REFERENCE_REVISION){return None;}
    let Value::Object(commands)=root.remove("commands")? else{return None;};
    if commands.is_empty()||commands.len()>32{return None;}
    let mut measures=0;
    for (name,grant) in &commands{
        if name.is_empty()||name.len()>NAME_MAX as usize||!name.bytes().all(|b|
            b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'.'|b'_'|b'-')){return None;}
        let grant=grant.as_object()?;
        let expected_keys=if grant.get("effect")?.as_str()?=="create_body"{5}else{4};
        if grant.len()!=expected_keys{return None;}
        let blob=grant.get("blob")?.as_str()?;
        if blob.len()!=40||!blob.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){
            return None;
        }
        if !(1..=128*1024).contains(&grant.get("bytes")?.as_u64()?){return None;}
        let variants=grant.get("variants")?.as_array()?;
        match grant.get("effect")?.as_str()?{
            "measure"=>{
                measures+=1;
                if variants.len()!=1||!variants[0].as_object()?.is_empty(){return None;}
            },
            "create_parameter"=>{
                // Shared ParameterTable owns this exact declaration/ack contract.
                if variants.len()!=1||variants[0]!=serde_json::json!({
                    "name":"identifier","expression":"length","unit":"mm"
                }){return None;}
            },
            "consume_tool"=>{
                if variants.len()!=1||variants[0]!=serde_json::json!({
                    "operation":"boolean_operation","target":"owned_body",
                    "tools":"single_owned_tool","keep_tools":"false"
                }){return None;}
            },
            "create_body"=>{
                let operations=grant.get("operations")?.as_array()?;
                if !operations.contains(&Value::String("new".into()))||operations.len()>4
                    ||operations.iter().enumerate().any(|(i,op)|
                        !matches!(op.as_str(),Some("new"|"join"|"cut"|"intersect"))||operations[..i].contains(op)){
                    return None;
                }
                if variants.is_empty()||variants.len()>4{return None;}
                for (i,variant) in variants.iter().enumerate(){
                    let fields=variant.as_object()?;
                    if fields.is_empty()||fields.len()>8||variants[..i].contains(variant){return None;}
                    for (field,kind) in fields{
                        if !valid_name(field)||matches!(field.as_str(),"operation"|"body_name"|"targets")
                            ||!matches!(kind.as_str(),Some("length"|"length_ref"|"point")){return None;}
                    }
                }
            },
            _=>return None,
        }
    }
    (measures==1).then_some(commands)
}

fn creation<'a>(grant:&Value,params:&'a Map<String,Value>,parameters:&ParameterTable)->Option<&'a str>{
    if params.get("operation")?.as_str()? != "new"||!operation_granted(grant,"new"){return None;}
    let body=params.get("body_name")?.as_str()?;
    if !valid_name(body){return None;}
    primitive_fields(grant,params,parameters).then_some(body)
}

fn mutation<'a>(grant:&Value,params:&'a Map<String,Value>,parameters:&ParameterTable,owned:&BTreeSet<String>)->Option<&'a str>{
    let operation=params.get("operation")?.as_str()?;
    if !boolean_operation(operation)||!operation_granted(grant,operation){return None;}
    let target=single_name(params.get("targets")?)?;
    if !owned.contains(target){return None;}
    primitive_fields(grant,params,parameters).then_some(target)
}

fn consume_tool<'a>(params:&'a Map<String,Value>,owned:&BTreeSet<String>)->Option<(&'a str,&'a str)>{
    if params.len()!=4||!boolean_operation(params.get("operation")?.as_str()?)
        ||params.get("keep_tools")?.as_bool()!=Some(false){return None;}
    let target=params.get("target")?.as_str()?;
    let tool=single_name(params.get("tools")?)?;
    if target==tool||!owned.contains(target)||!owned.contains(tool){return None;}
    Some((target,tool))
}

fn boolean_operation(operation:&str)->bool{
    matches!(operation,"join"|"cut"|"intersect")
}

fn single_name(value:&Value)->Option<&str>{
    let rows=value.as_array()?;
    if rows.len()!=1{return None;}
    rows[0].as_str().filter(|name|valid_name(name))
}

fn operation_granted(grant:&Value,operation:&str)->bool{
    grant["operations"].as_array().is_some_and(|ops|ops.iter().any(|op|op.as_str()==Some(operation)))
}

fn primitive_fields(grant:&Value,params:&Map<String,Value>,parameters:&ParameterTable)->bool{
    grant["variants"].as_array().is_some_and(|variants|variants.iter().any(|variant|{
        let Some(fields)=variant.as_object() else{return false;};
        params.len()==fields.len()+2&&fields.iter().all(|(key,kind)|{
            params.get(key).is_some_and(|v|match kind.as_str(){
                Some("length")=>v.as_f64().is_some_and(|n|n.is_finite()&&n>0.0&&n<=MAX_DIM),
                Some("length_ref")=>parameters.resolve(v).is_ok(),
                Some("point")=>point(v).is_some_and(|p|p.iter().all(|n|n.abs()<=MAX_COORD)),
                _=>false,
            })
        })
    }))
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

fn inventory_reply(reply:&Map<String,Value>,expected:&BTreeSet<String>,created:&[&str],changed:&[&str],removed:&[&str])->bool{
    // One generic observed transition; never infer inventories from the request.
    let set=|rows:&[&str]|rows.iter().map(|name|(*name).to_owned()).collect::<BTreeSet<_>>();
    reply.len()==4&&reply.get("bodies").and_then(names).as_ref()==Some(expected)
        &&reply.get("created_bodies").and_then(names)==Some(set(created))
        &&reply.get("changed_bodies").and_then(names)==Some(set(changed))
        &&reply.get("removed_bodies").and_then(names)==Some(set(removed))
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
    fn registry_is_data_driven_and_unknown_rules_fail_closed(){
        let mut data:Value=serde_json::from_str(MANIFEST).unwrap();
        let original=parse_registry(MANIFEST.as_bytes()).unwrap();
        assert_eq!(original.len(),5);
        // Add a new command with an already supported field/effect contract;
        // the same validator operates on data, not a Rust shape dispatch.
        data["commands"]["solid.future"]=data["commands"]["solid.sphere"].clone();
        let candidate=parse_registry(data.to_string().as_bytes()).unwrap();
        assert_eq!(creation(&candidate["solid.future"],&strict_object(SPHERE).unwrap(),&ParameterTable::default()),Some("Round"));
        data["commands"]["solid.future"]["variants"][0]["radius"]=json!("expression");
        assert!(parse_registry(data.to_string().as_bytes()).is_none());
        data["commands"]["solid.future"]=data["commands"]["solid.sphere"].clone();
        data["commands"]["solid.future"]["effect"]=json!("execute_anything");
        assert!(parse_registry(data.to_string().as_bytes()).is_none());
    }

    #[test]
    fn same_policy_tracks_multiple_primitives_without_geometry(){
        let mut t=transaction();
        let (cmd,_)=t.begin("solid.box",BOX).unwrap();
        assert_eq!(cmd.name(),"solid.box");
        assert_eq!(cmd.effect(),CommandEffect::CreateBody);
        t.complete(Ok(&response("BoxBody",&["BoxBody"]))).unwrap();
        let (cmd,_)=t.begin("solid.sphere",SPHERE).unwrap();
        assert_eq!(cmd.params()["radius"],3);
        assert_eq!(cmd.effect(),CommandEffect::CreateBody);
        t.complete(Ok(&response("Round",&["Round","BoxBody"]))).unwrap();
        let (cmd,_)=t.begin("inspect.measure",b"{}").unwrap();
        assert_eq!(cmd.effect(),CommandEffect::Measure);
        t.complete(Ok(&measure(&["BoxBody","Round"]))).unwrap();
        t.engine_finished(true).unwrap();
        assert!(t.finished());
        assert_eq!(t.calls(),3);
        assert_eq!(t.bodies().len(),2);
    }

    #[test]
    fn confirmed_lengths_are_shared_across_primitives_without_rewriting(){
        const DECL:&[u8]=br#"{"name":"size_mm","expression":10,"unit":"mm"}"#;
        const ACK:&[u8]=br#"{"name":"size_mm","unit":"mm","value":10,"display_value":10}"#;
        const SYMBOLIC:&[u8]=br#"{"radius":"size_mm","center":[0,0,0],"body_name":"Round","operation":"new"}"#;
        const SYMBOLIC_BOX:&[u8]=br#"{"length":"size_mm","width":40,"height":10,"center":[0,0,0],"body_name":"Plate","operation":"new"}"#;
        let mut t=transaction();
        assert!(matches!(t.begin("solid.sphere",SYMBOLIC),Err(Failure::Policy)));
        let mut t=transaction();
        let (cmd,_)=t.begin("parameters.add",DECL).unwrap();
        assert_eq!(cmd.effect(),CommandEffect::CreateParameter);
        assert_eq!(t.parameter_count(),0);
        t.complete(Ok(ACK)).unwrap();
        assert_eq!(t.parameter_count(),1);
        let (cmd,_)=t.begin("solid.box",SYMBOLIC_BOX).unwrap();
        assert_eq!(cmd.params()["length"],"size_mm");
        t.complete(Ok(&response("Plate",&["Plate"]))).unwrap();
        let (cmd,_)=t.begin("solid.sphere",SYMBOLIC).unwrap();
        assert_eq!(cmd.params()["radius"],"size_mm");
        t.complete(Ok(&response("Round",&["Plate","Round"]))).unwrap();
        t.begin("inspect.measure",b"{}").unwrap();
        t.complete(Ok(&measure(&["Plate","Round"]))).unwrap();
        t.engine_finished(true).unwrap();
        assert!(t.finished());
    }

    #[test]
    fn parameter_denials_latch_and_do_not_create_authority(){
        const DECL:&[u8]=br#"{"name":"size_mm","expression":10,"unit":"mm"}"#;
        const ACK:&[u8]=br#"{"name":"size_mm","unit":"mm","value":10,"display_value":10}"#;
        let mut t=transaction();
        t.begin("parameters.add",DECL).unwrap();
        assert_eq!(t.complete(Ok(br#"{"name":"size_mm","unit":"mm","value":11,"display_value":10}"#)),Err(Failure::Host));
        assert_eq!(t.parameter_count(),0);
        assert!(matches!(t.begin("solid.box",BOX),Err(Failure::Host)));
        let mut t=transaction();
        t.begin("parameters.add",DECL).unwrap();
        t.complete(Ok(ACK)).unwrap();
        assert!(matches!(t.begin("parameters.add",DECL),Err(Failure::Policy)));
        let mut t=transaction();
        t.begin("solid.box",BOX).unwrap();
        t.complete(Ok(&response("BoxBody",&["BoxBody"]))).unwrap();
        assert!(matches!(t.begin("parameters.add",DECL),Err(Failure::Sequence)));
        for raw in [
            br#"{"radius":"size_mm*2","center":[0,0,0],"body_name":"Round","operation":"new"}"#.as_slice(),
            br#"{"radius":3,"center":["size_mm",0,0],"body_name":"Round","operation":"new"}"#,
            br#"{"radius":"foreign_mm","center":[0,0,0],"body_name":"Round","operation":"new"}"#,
        ]{
            let mut t=transaction();
            t.begin("parameters.add",DECL).unwrap();
            t.complete(Ok(ACK)).unwrap();
            assert!(matches!(t.begin("solid.sphere",raw),Err(Failure::Policy)));
            assert_eq!(t.calls(),1);
        }
        let mut t=transaction();
        for i in 0..MAX_PARAMETERS{
            let name=format!("p{i}");
            let raw=json!({"name":name,"expression":10,"unit":"mm"}).to_string();
            let ack=json!({"name":name,"unit":"mm","value":10,"display_value":10}).to_string();
            t.begin("parameters.add",raw.as_bytes()).unwrap();
            t.complete(Ok(ack.as_bytes())).unwrap();
        }
        assert!(matches!(t.begin("parameters.add",DECL),Err(Failure::Quota)));
    }

    #[test]
    fn generic_mutation_and_consumption_track_only_owned_bodies(){
        let mut t=transaction();
        t.begin("solid.box",BOX).unwrap();
        t.complete(Ok(&response("BoxBody",&["BoxBody"]))).unwrap();
        t.begin("solid.sphere",SPHERE).unwrap();
        t.complete(Ok(&response("Round",&["Round","BoxBody"]))).unwrap();
        let cut:&[u8]=br#"{"radius":3,"center":[0,0,0],"targets":["BoxBody"],"operation":"cut"}"#;
        let (cmd,_)=t.begin("solid.sphere",cut).unwrap();
        assert_eq!(cmd.effect(),CommandEffect::ModifyBody);
        let changed=json!({"bodies":["BoxBody","Round"],"created_bodies":[],"changed_bodies":["BoxBody"],"removed_bodies":[]});
        t.complete(Ok(changed.to_string().as_bytes())).unwrap();
        let (cmd,_)=t.begin("solid.combine",br#"{"operation":"join","target":"BoxBody","tools":["Round"],"keep_tools":false}"#).unwrap();
        assert_eq!(cmd.effect(),CommandEffect::ConsumeTool);
        let combined=json!({"bodies":["BoxBody"],"created_bodies":[],"changed_bodies":["BoxBody"],"removed_bodies":["Round"]});
        t.complete(Ok(combined.to_string().as_bytes())).unwrap();
        assert_eq!(t.bodies(),&BTreeSet::from(["BoxBody".to_owned()]));
        assert_eq!(t.created.len(),2);
        assert_eq!(t.mutations,2);
        t.begin("inspect.measure",b"{}").unwrap();
        t.complete(Ok(&measure(&["BoxBody"]))).unwrap();
        t.engine_finished(true).unwrap();
        assert!(t.finished());
    }

    #[test]
    fn known_primitive_operation_is_denied_without_explicit_grant(){
        let mut t=transaction();
        t.registry.get_mut("solid.sphere").unwrap()["operations"]=json!(["new"]);
        t.begin("solid.box",BOX).unwrap();
        t.complete(Ok(&response("BoxBody",&["BoxBody"]))).unwrap();
        assert!(matches!(t.begin("solid.sphere",br#"{"radius":3,"center":[0,0,0],"targets":["BoxBody"],"operation":"cut"}"#),Err(Failure::Policy)));
    }

    #[test]
    fn consumed_names_cannot_be_reissued_within_transaction(){
        let mut t=transaction();
        t.begin("solid.box",BOX).unwrap();
        t.complete(Ok(&response("BoxBody",&["BoxBody"]))).unwrap();
        t.begin("solid.sphere",SPHERE).unwrap();
        t.complete(Ok(&response("Round",&["BoxBody","Round"]))).unwrap();
        t.begin("solid.combine",br#"{"operation":"join","target":"BoxBody","tools":["Round"],"keep_tools":false}"#).unwrap();
        t.complete(Ok(br#"{"bodies":["BoxBody"],"created_bodies":[],"changed_bodies":["BoxBody"],"removed_bodies":["Round"]}"#)).unwrap();
        assert!(matches!(t.begin("solid.sphere",SPHERE),Err(Failure::Policy)));
    }

    #[test]
    fn foreign_selectors_ambiguous_replies_and_mutation_quotas_latch(){
        fn ready()->NamedTransaction{
            let mut t=transaction();
            t.begin("solid.box",BOX).unwrap();
            t.complete(Ok(&response("BoxBody",&["BoxBody"]))).unwrap();
            t.begin("solid.sphere",SPHERE).unwrap();
            t.complete(Ok(&response("Round",&["BoxBody","Round"]))).unwrap();
            t
        }
        let cut:&[u8]=br#"{"radius":3,"center":[0,0,0],"targets":["BoxBody"],"operation":"cut"}"#;
        let combine:&[u8]=br#"{"operation":"join","target":"BoxBody","tools":["Round"],"keep_tools":false}"#;
        for (command,raw) in [
            ("solid.sphere",br#"{"radius":3,"center":[0,0,0],"targets":["*"],"operation":"cut"}"#.as_slice()),
            ("solid.sphere",br#"{"radius":3,"center":[0,0,0],"targets":["Foreign"],"operation":"cut"}"#),
            ("solid.sphere",br#"{"radius":3,"center":[0,0,0],"targets":["BoxBody","Round"],"operation":"cut"}"#),
            ("solid.sphere",br#"{"radius":3,"center":[0,0,0],"targets":["BoxBody"],"operation":"cut","participants":["*"]}"#),
            ("solid.combine",br#"{"operation":"join","target":"BoxBody","tools":["BoxBody"],"keep_tools":false}"#),
            ("solid.combine",br#"{"operation":"join","target":"BoxBody","tools":["Foreign"],"keep_tools":false}"#),
            ("solid.combine",br#"{"operation":"join","target":"Foreign","tools":["Round"],"keep_tools":false}"#),
            ("solid.combine",br#"{"operation":"join","target":"BoxBody","tools":["Round"],"keep_tools":true}"#),
        ]{
            let mut t=ready();
            assert!(matches!(t.begin(command,raw),Err(Failure::Policy)));
            assert!(matches!(t.begin("solid.sphere",cut),Err(Failure::Policy)));
        }
        for (command,request,reply) in [
            ("solid.sphere",cut,json!({"bodies":["BoxBody","Round"],"created_bodies":[],"changed_bodies":["Round"],"removed_bodies":[]})),
            ("solid.sphere",cut,json!({"bodies":["Round"],"created_bodies":[],"changed_bodies":[],"removed_bodies":["BoxBody"]})),
            ("solid.sphere",cut,json!({"bodies":["BoxBody","Round"],"created_bodies":[],"changed_bodies":[],"removed_bodies":[]})),
            ("solid.combine",combine,json!({"bodies":["BoxBody","Round"],"created_bodies":[],"changed_bodies":["BoxBody"],"removed_bodies":[]})),
            ("solid.combine",combine,json!({"bodies":["BoxBody","Foreign"],"created_bodies":["Foreign"],"changed_bodies":["BoxBody"],"removed_bodies":["Round"]})),
        ]{
            let mut t=ready();
            t.begin(command,request).unwrap();
            assert_eq!(t.complete(Ok(reply.to_string().as_bytes())),Err(Failure::Host));
            assert_eq!(t.bodies().len(),2);
            assert!(matches!(t.begin("inspect.measure",b"{}"),Err(Failure::Host)));
        }
        let mut t=ready();
        t.mutations=MAX_MUTATIONS;
        assert!(matches!(t.begin("solid.sphere",cut),Err(Failure::Quota)));
        let mut t=ready();
        t.created=(0..MAX_BODIES).map(|i|format!("Used{i}")).collect();
        assert!(matches!(t.begin("solid.box",BOX),Err(Failure::Quota)));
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

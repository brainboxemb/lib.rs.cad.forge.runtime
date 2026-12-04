//! Experimental host-authoritative Box transaction policy; length parameters are opt-in.
//! No I/O, interpreter, CAD link or publication implementation.
//! Trusted adapters own deadline enforcement, staging cleanup and measurements.
use serde_json::{Value,Map};
use crate::staged_parameters::{LengthDeclaration, ParameterTable, ParametricBox, MAX_PARAMETERS};
use crate::staged_holes::{HoleTable, TopHole, MAX_HOLES};
use std::time::{Duration,Instant};

pub(crate) const MAX_REQUEST:usize=4096;
const MAX_REPLY:usize=64*1024;
const MAX_TOTAL:usize=128*1024;
const MAX_CALL:Duration=Duration::from_secs(5);
const MAX_RUN:Duration=Duration::from_secs(15);
pub(crate) const MAX_DIM:f64=1000.0;
pub(crate) const MAX_COORD:f64=10000.0;

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct DesktopBinding {pub document_id:String,pub revision:u64}

#[derive(Clone,Debug,PartialEq)]
pub struct BoxSpec {
    pub length:f64,pub width:f64,pub height:f64,
    pub corner:[f64;3],pub body_name:String,
}

#[derive(Clone,Debug,PartialEq)]
pub enum StageCommand {Box(BoxSpec),Measure,AddLength(LengthDeclaration),ParametricBox(ParametricBox),Hole(TopHole)}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Failure {Policy,Quota,Timeout,Sequence,Host,Guest,Measurement,Stale}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Phase {Ready,ParameterPending,BoxPending,BoxDone,HolePending,MeasurePending,Measured,GuestDone,Authorized,Failed(Failure)}

/// Trusted adapter supplies this from a fresh reopening of its own staged file.
/// Guest output must never be converted into this evidence.
pub struct ReopenedBox {
    pub body_count:usize,pub closed:bool,pub body_name:String,
    pub volume_mm3:f64,pub min:[f64;3],pub max:[f64;3],
}

/// One-shot authorization for this host-owned transaction. Not a guest token.
#[must_use]
pub struct PublicationPermit {binding:DesktopBinding}

impl PublicationPermit {
    pub fn binding(&self)->&DesktopBinding {&self.binding}
}

pub struct BoxTransaction {
    binding:DesktopBinding,
    started:Instant,
    call_started:Option<Instant>,
    phase:Phase,
    spec:Option<BoxSpec>,
    parameters:Option<ParameterTable>,
    pending_length:Option<LengthDeclaration>,
    top_holes:bool,
    holes:Option<HoleTable>,
    pending_hole:Option<TopHole>,
    bytes:usize,
    calls:usize,
}

impl BoxTransaction {
    pub fn new(binding:DesktopBinding)->Self {
        Self{binding,started:Instant::now(),call_started:None,phase:Phase::Ready,spec:None,
            parameters:None,pending_length:None,top_holes:false,holes:None,pending_hole:None,bytes:0,calls:0}
    }

    /// Experimental declaration/Box/measure gate. Never permits publication.
    pub fn with_length_parameters(binding:DesktopBinding)->Self{
        let mut transaction=Self::new(binding);
        transaction.parameters=Some(ParameterTable::default());
        transaction
    }

    /// Explicit experimental top-hole mode; no publication.
    pub fn with_top_holes(binding:DesktopBinding)->Self{
        let mut t=Self::new(binding);
        t.top_holes=true;
        t
    }

    pub fn failure(&self)->Option<Failure>{
        if let Phase::Failed(reason)=self.phase{Some(reason)}else{None}
    }

    pub fn calls(&self)->usize{self.calls}
    pub fn bytes(&self)->usize{self.bytes}

    /// Called by the trusted transport before sending any CAD request.
    /// Returned duration is an upper bound the adapter must enforce externally.
    pub fn begin(&mut self,name:&str,raw:&[u8])->Result<(StageCommand,Duration),Failure>{
        self.check_time()?;
        if raw.len()>MAX_REQUEST || name.len()>64{return self.fail(Failure::Quota);}
        self.charge(raw.len()+name.len())?;
        let max_calls=if self.parameters.is_some(){MAX_PARAMETERS+2}else if self.top_holes{MAX_HOLES+2}else{2};
        if self.calls>=max_calls{return self.fail(Failure::Quota);}
        let params=match strict_object(raw){Some(value)=>value,None=>return self.fail(Failure::Policy)};
        let command=match (self.phase,name){
            (Phase::Ready,"parameters.add")=>{
                let Some(table)=self.parameters.as_ref() else{return self.fail(Failure::Policy);};
                let declaration=match table.prepare(raw){Ok(d)=>d,Err(f)=>return self.fail(f)};
                self.pending_length=Some(declaration.clone());
                self.phase=Phase::ParameterPending;
                StageCommand::AddLength(declaration)
            }
            (Phase::Ready,"solid.box")=>{
                let command=if let Some(table)=self.parameters.as_ref().filter(|_|params.contains_key("center")){
                    let model=match table.decode_box(raw){Ok(m)=>m,Err(f)=>return self.fail(f)};
                    self.spec=Some(model.expected.clone());
                    StageCommand::ParametricBox(model)
                }else{
                    if self.parameters.as_ref().is_some_and(|t|!t.is_empty()){return self.fail(Failure::Policy);}
                    let Some(spec)=parse_box(&params) else{return self.fail(Failure::Policy)};
                    self.spec=Some(spec.clone());
                    StageCommand::Box(spec)
                };
                self.phase=Phase::BoxPending;
                command
            }
            (Phase::BoxDone,"solid.hole") if self.top_holes=>{
                let Some(table)=self.holes.as_ref() else{return self.fail(Failure::Sequence);};
                let hole=match table.prepare(raw){Ok(h)=>h,Err(f)=>return self.fail(f)};
                self.pending_hole=Some(hole.clone());
                self.phase=Phase::HolePending;
                StageCommand::Hole(hole)
            }
            (Phase::BoxDone,"inspect.measure") if params.is_empty()=>{
                if self.top_holes&&self.holes.as_ref().is_none_or(HoleTable::is_empty){
                    return self.fail(Failure::Sequence);
                }
                self.phase=Phase::MeasurePending;
                StageCommand::Measure
            }
            _=>return self.fail(Failure::Policy),
        };
        self.calls+=1;
        self.call_started=Some(Instant::now());
        Ok((command,MAX_CALL.min(MAX_RUN.saturating_sub(self.started.elapsed()))))
    }

    /// The actual host adapter reports the command outcome and raw response.
    /// A callback error/timeout must never be retried on this transaction.
    pub fn complete(&mut self,raw:Result<&[u8],Failure>)->Result<(),Failure>{
        self.check_time()?;
        let next=match self.phase{
            Phase::ParameterPending=>Phase::Ready,
            Phase::BoxPending=>Phase::BoxDone,
            Phase::HolePending=>Phase::BoxDone,
            Phase::MeasurePending=>Phase::Measured,
            _=>return self.fail(Failure::Sequence),
        };
        let raw=match raw{Ok(raw)=>raw,Err(reason)=>return self.fail(reason)};
        if raw.len()>MAX_REPLY{return self.fail(Failure::Quota);}
        self.charge(raw.len())?;
        if self.phase==Phase::ParameterPending{
            let Some(declaration)=self.pending_length.take() else{return self.fail(Failure::Sequence);};
            let Some(table)=self.parameters.as_mut() else{return self.fail(Failure::Sequence);};
            if let Err(f)=table.confirm(declaration,raw){return self.fail(f);}
            self.call_started=None;
            self.phase=next;
            return Ok(());
        }
        if self.phase==Phase::HolePending{
            let Some(hole)=self.pending_hole.take() else{return self.fail(Failure::Sequence);};
            let Some(table)=self.holes.as_mut() else{return self.fail(Failure::Sequence);};
            if let Err(f)=table.confirm(hole,raw){return self.fail(f);}
            self.call_started=None;
            self.phase=next;
            return Ok(());
        }
        let Some(reply)=strict_object(raw) else{return self.fail(Failure::Host)};
        let spec=self.spec.as_ref().expect("pending fixture");
        let valid=match self.phase{
            Phase::BoxPending=>body_reply(&reply,spec),
            Phase::MeasurePending=>measurement_reply(&reply,spec,self.holes.as_ref()),
            _=>false,
        };
        if !valid{return self.fail(Failure::Host);}
        if self.phase==Phase::BoxPending&&self.top_holes{
            self.holes=Some(HoleTable::new(spec.clone()));
        }
        self.call_started=None;
        self.phase=next;
        Ok(())
    }

    /// Only the host engine outcome is authoritative, never a guest JSON ok flag.
    pub fn engine_finished(&mut self,successful:bool)->Result<(),Failure>{
        self.check_time()?;
        if !successful{return self.fail(Failure::Guest);}
        if self.phase!=Phase::Measured{return self.fail(Failure::Sequence);}
        self.phase=Phase::GuestDone;
        Ok(())
    }

    /// Adapter must save/reopen independently, measure, and recheck the actual
    /// active desktop binding. It must not publish after any earlier failure.
    pub fn authorize(&mut self,current:&DesktopBinding,reopened:&ReopenedBox)->Result<PublicationPermit,Failure>{
        self.check_time()?;
        if self.phase!=Phase::GuestDone{return self.fail(Failure::Sequence);}
        // Numeric geometry alone is insufficient to prove associative parameters.
        if self.parameters.is_some()||self.top_holes{return self.fail(Failure::Policy);}
        if current!=&self.binding{return self.fail(Failure::Stale);}
        if !matches_box(self.spec.as_ref().expect("measured fixture"),reopened){
            return self.fail(Failure::Measurement);
        }
        self.phase=Phase::Authorized;
        Ok(PublicationPermit{binding:self.binding.clone()})
    }

    /// Explicit trusted host cancellation or external deadline failure.
    pub fn abort(&mut self,reason:Failure){if self.failure().is_none(){self.phase=Phase::Failed(reason);}}

    fn check_time(&mut self)->Result<(),Failure>{
        if let Some(reason)=self.failure(){return Err(reason);}
        if self.started.elapsed()>=MAX_RUN || self.call_started.is_some_and(|t|t.elapsed()>=MAX_CALL){
            return self.fail(Failure::Timeout);
        }
        Ok(())
    }

    fn charge(&mut self,amount:usize)->Result<(),Failure>{
        match self.bytes.checked_add(amount).filter(|n|*n<=MAX_TOTAL){
            Some(n)=>{self.bytes=n;Ok(())}
            None=>self.fail(Failure::Quota),
        }
    }

    fn fail<T>(&mut self,reason:Failure)->Result<T,Failure>{
        self.abort(reason);
        Err(self.failure().expect("latched failure"))
    }
}

// Bounded recursive structural decoder; serde_json parses scalar tokens.
// Reject duplicate decoded keys at every object depth, including escaped aliases.
pub(crate) fn strict_object(raw:&[u8])->Option<Map<String,Value>>{
    let mut rest=std::str::from_utf8(raw).ok()?;
    let value=strict_value(&mut rest,0)?;
    if !rest.trim_matches(json_ws).is_empty(){return None;}
    match value{Value::Object(map)=>Some(map),_=>None}
}

fn strict_value(rest:&mut &str,depth:usize)->Option<Value>{
    if depth>8{return None;}
    *rest=rest.trim_start_matches(json_ws);
    if let Some(tail)=rest.strip_prefix('{'){
        *rest=tail.trim_start_matches(json_ws);
        let mut out=Map::new();
        if let Some(tail)=rest.strip_prefix('}'){*rest=tail;return Some(Value::Object(out));}
        loop{
            let mut key=serde_json::Deserializer::from_str(rest).into_iter::<String>();
            let name=key.next()?.ok()?;
            *rest=rest.get(key.byte_offset()..)?.trim_start_matches(json_ws).strip_prefix(':')?;
            let parsed=strict_value(rest,depth+1)?;
            if out.insert(name,parsed).is_some(){return None;}
            *rest=rest.trim_start_matches(json_ws);
            if let Some(tail)=rest.strip_prefix('}'){*rest=tail;return Some(Value::Object(out));}
            *rest=rest.strip_prefix(',')?.trim_start_matches(json_ws);
        }
    }
    if let Some(tail)=rest.strip_prefix('['){
        *rest=tail.trim_start_matches(json_ws);
        let mut out=Vec::new();
        if let Some(tail)=rest.strip_prefix(']'){*rest=tail;return Some(Value::Array(out));}
        loop{
            out.push(strict_value(rest,depth+1)?);
            *rest=rest.trim_start_matches(json_ws);
            if let Some(tail)=rest.strip_prefix(']'){*rest=tail;return Some(Value::Array(out));}
            *rest=rest.strip_prefix(',')?;
        }
    }
    let mut scalar=serde_json::Deserializer::from_str(rest).into_iter::<Value>();
    let parsed=scalar.next()?.ok()?;
    *rest=rest.get(scalar.byte_offset()..)?;
    (!parsed.is_array() && !parsed.is_object()).then_some(parsed)
}

fn json_ws(c:char)->bool{matches!(c,' '|'\t'|'\r'|'\n')}

fn parse_box(p:&Map<String,Value>)->Option<BoxSpec>{
    if p.len()!=6 || p.get("operation")?.as_str()? != "new"{return None;}
    let dim=|key:&str|p.get(key)?.as_f64().filter(|n|n.is_finite()&&*n>0.0&&*n<=MAX_DIM);
    let name=p.get("body_name")?.as_str()?;
    if name.is_empty() || name.len()>64 || !name.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'){return None;}
    let corner=triple(p.get("corner")?)?;
    let spec=BoxSpec{length:dim("length")?,width:dim("width")?,height:dim("height")?,corner,body_name:name.into()};
    if corner.iter().zip([spec.length,spec.width,spec.height]).any(|(x,d)|x.abs()>MAX_COORD||(x+d).abs()>MAX_COORD){return None;}
    Some(spec)
}

fn triple(v:&Value)->Option<[f64;3]>{
    let a=v.as_array()?;
    if a.len()!=3{return None;}
    let result=[a[0].as_f64()?,a[1].as_f64()?,a[2].as_f64()?];
    result.iter().all(|v|v.is_finite()).then_some(result)
}

fn body_reply(p:&Map<String,Value>,s:&BoxSpec)->bool{
    // Exact fixture-specific response, not a general SolidCraft result schema.
    p.len()==4 && p.get("created_bodies")==Some(&serde_json::json!([s.body_name]))
        && p.get("bodies")==Some(&serde_json::json!([s.body_name]))
        && p.get("changed_bodies")==Some(&serde_json::json!([]))
        && p.get("removed_bodies")==Some(&serde_json::json!([]))
}

fn measurement_reply(p:&Map<String,Value>,s:&BoxSpec,holes:Option<&HoleTable>)->bool{
    // Strict top-level and nested shape. Adapter must supply normalized trusted
    // measurements, not directly forward arbitrary native or guest metadata.
    let Some(rows)=p.get("bodies").and_then(Value::as_array) else{return false};
    if p.len()!=2 || p.get("body_count").and_then(Value::as_u64)!=Some(1) || rows.len()!=1{return false;}
    let Some(row)=rows[0].as_object() else{return false};
    let Some(bbox)=row.get("bbox").and_then(Value::as_object) else{return false};
    if row.len()!=4 || bbox.len()!=2{return false;}
    let (Some(name),Some(closed),Some(volume),Some(min),Some(max))=(
        row.get("name").and_then(Value::as_str),row.get("closed").and_then(Value::as_bool),
        row.get("volume_mm3").and_then(Value::as_f64),bbox.get("min").and_then(triple),bbox.get("max").and_then(triple)
    )else{return false;};
    let measured=ReopenedBox{body_count:1,closed,body_name:name.into(),volume_mm3:volume,min,max};
    if let Some(table)=holes{table.matches(&measured)}else{matches_box(s,&measured)}
}

fn matches_box(s:&BoxSpec,m:&ReopenedBox)->bool{
    let close=|a:f64,b:f64|a.is_finite()&&(a-b).abs()<=1e-6_f64.max(b.abs()*1e-8);
    m.body_count==1 && m.closed && m.body_name==s.body_name
        && close(m.volume_mm3,s.length*s.width*s.height)
        && (0..3).all(|i|close(m.min[i],s.corner[i])&&close(m.max[i],s.corner[i]+[s.length,s.width,s.height][i]))
}

#[cfg(test)]
mod tests{
    use super::*;
    const BOX:&[u8]=br#"{"length":60,"width":40,"height":10,"corner":[-30,-20,-5],"body_name":"FixtureBody","operation":"new"}"#;
    const BODY:&[u8]=br#"{"created_bodies":["FixtureBody"],"changed_bodies":[],"removed_bodies":[],"bodies":["FixtureBody"]}"#;
    const MEASURE:&[u8]=br#"{"body_count":1,"bodies":[{"name":"FixtureBody","closed":true,"volume_mm3":24000,"bbox":{"min":[-30,-20,-5],"max":[30,20,5]}}]}"#;
    fn binding()->DesktopBinding{DesktopBinding{document_id:"previous".into(),revision:7}}
    fn observed()->ReopenedBox{ReopenedBox{body_count:1,closed:true,body_name:"FixtureBody".into(),volume_mm3:24000.,min:[-30.,-20.,-5.],max:[30.,20.,5.]}}
    fn complete_fixture(t:&mut BoxTransaction){
        assert!(matches!(t.begin("solid.box",BOX).unwrap().0,StageCommand::Box(_)));
        t.complete(Ok(BODY)).unwrap();
        assert_eq!(t.begin("inspect.measure",b"{}").unwrap().0,StageCommand::Measure);
        t.complete(Ok(MEASURE)).unwrap();
    }
    #[test]
    fn parametric_transaction_is_opt_in_and_cannot_publish(){
        const DECL:&[u8]=br#"{"name":"width_mm","expression":60,"unit":"mm"}"#;
        const ACK:&[u8]=br#"{"name":"width_mm","unit":"mm","value":60,"display_value":60}"#;
        const PARAM_BOX:&[u8]=br#"{"length":"width_mm","width":40,"height":10,"center":[0,0,0],"body_name":"FixtureBody","operation":"new"}"#;
        let mut fixed=BoxTransaction::new(binding());
        assert_eq!(fixed.begin("parameters.add",DECL).unwrap_err(),Failure::Policy);
        let mut t=BoxTransaction::with_length_parameters(binding());
        assert!(matches!(t.begin("parameters.add",DECL).unwrap().0,StageCommand::AddLength(_)));
        t.complete(Ok(ACK)).unwrap();
        let StageCommand::ParametricBox(model)=t.begin("solid.box",PARAM_BOX).unwrap().0 else{panic!("typed symbolic box");};
        assert_eq!(model.expected.length,60.0);
        assert_eq!(model.expected.corner,[-30.,-20.,-5.]);
        t.complete(Ok(BODY)).unwrap();
        t.begin("inspect.measure",b"{}").unwrap();
        t.complete(Ok(MEASURE)).unwrap();
        t.engine_finished(true).unwrap();
        assert_eq!(t.calls(),3);
        assert_eq!(t.authorize(&binding(),&observed()).err(),Some(Failure::Policy));
        let mut wrong=BoxTransaction::with_length_parameters(binding());
        wrong.begin("parameters.add",DECL).unwrap();
        assert_eq!(wrong.complete(Ok(b"{}")),Err(Failure::Host));
        assert_eq!(wrong.begin("solid.box",PARAM_BOX).unwrap_err(),Failure::Host);
        assert_eq!(wrong.engine_finished(true),Err(Failure::Host));
    }
    #[test]
    fn hole_mode_requires_confirmed_hole_and_refuses_publication(){
        const HOLE:&[u8]=br#"{"targets":["FixtureBody"],"position":[0,0,5],"direction":[0,0,-1],"diameter":6}"#;
        const ACK:&[u8]=br#"{"created_bodies":[],"changed_bodies":["FixtureBody"],"removed_bodies":[],"bodies":["FixtureBody"],"feature":1}"#;
        let mut t=BoxTransaction::with_top_holes(binding());
        t.begin("solid.box",BOX).unwrap();
        t.complete(Ok(BODY)).unwrap();
        assert_eq!(t.begin("inspect.measure",b"{}").unwrap_err(),Failure::Sequence);

        let mut t=BoxTransaction::with_top_holes(binding());
        t.begin("solid.box",BOX).unwrap();
        t.complete(Ok(BODY)).unwrap();
        assert!(matches!(t.begin("solid.hole",HOLE).unwrap().0,StageCommand::Hole(_)));
        t.complete(Ok(ACK)).unwrap();
        t.begin("inspect.measure",b"{}").unwrap();
        let mut measured:Value=serde_json::from_slice(MEASURE).unwrap();
        let volume=24000.-90.*std::f64::consts::PI;
        measured["bodies"][0]["volume_mm3"]=serde_json::json!(volume);
        t.complete(Ok(&serde_json::to_vec(&measured).unwrap())).unwrap();
        t.engine_finished(true).unwrap();
        let mut actual=observed();actual.volume_mm3=volume;
        assert_eq!(t.authorize(&binding(),&actual).err(),Some(Failure::Policy));

        let mut t=BoxTransaction::with_top_holes(binding());
        t.begin("solid.box",BOX).unwrap();
        t.complete(Ok(BODY)).unwrap();
        t.begin("solid.hole",HOLE).unwrap();
        assert_eq!(t.complete(Ok(b"{}")),Err(Failure::Host));
        assert_eq!(t.begin("solid.hole",HOLE).unwrap_err(),Failure::Host);
    }
    #[test]
    fn successful_transaction_requires_independent_measurement_and_exact_binding(){
        let mut t=BoxTransaction::new(binding());
        complete_fixture(&mut t);
        t.engine_finished(true).unwrap();
        let permit=t.authorize(&binding(),&observed()).unwrap();
        assert_eq!(permit.binding(),&binding());
        assert_eq!(t.calls(),2);
        assert!(t.bytes()>0);
        assert!(t.authorize(&binding(),&observed()).is_err());
    }
    #[test]
    fn guest_success_cannot_clear_failure_or_skip_measurement(){
        let mut t=BoxTransaction::new(binding());
        assert_eq!(t.begin("document.open",b"{}").unwrap_err(),Failure::Policy);
        assert_eq!(t.engine_finished(true),Err(Failure::Policy));
        assert!(t.authorize(&binding(),&observed()).is_err());
        let mut t=BoxTransaction::new(binding());
        t.begin("solid.box",BOX).unwrap();
        t.complete(Ok(BODY)).unwrap();
        assert_eq!(t.engine_finished(true),Err(Failure::Sequence));
        let mut t=BoxTransaction::new(binding());
        complete_fixture(&mut t);
        assert_eq!(t.engine_finished(false),Err(Failure::Guest));
        assert!(t.authorize(&binding(),&observed()).is_err());
    }
    #[test]
    fn rejects_bad_commands_duplicate_fields_and_bounds(){
        for raw in [
            br#"{"length":60,"length":60,"width":40,"height":10,"corner":[0,0,0],"body_name":"B","operation":"new"}"#.as_slice(),
            br#"{"length":60,"\u006cength":60,"width":40,"height":10,"corner":[0,0,0],"body_name":"B","operation":"new"}"#,
            br#"{"length":"width_mm","width":40,"height":10,"corner":[0,0,0],"body_name":"B","operation":"new"}"#,
            br#"{"length":60,"width":40,"height":10,"corner":[0,0,0],"body_name":"B","operation":"cut"}"#,
            br#"{"length":60,"width":40,"height":10,"corner":[0,0,0],"body_name":"../B","operation":"new"}"#,
            br#"{"length":60,"width":40,"height":10,"corner":[0,0,0],"body_name":"B","operation":"new","path":"x"}"#,
            br#"{"length":1001,"width":40,"height":10,"corner":[0,0,0],"body_name":"B","operation":"new"}"#,
            br#"{"length":60,"width":40,"height":10,"corner":[0,0,0],"body_name":"B","operation":"new",}"#,
        ]{
            let mut t=BoxTransaction::new(binding());
            assert_eq!(t.begin("solid.box",raw).unwrap_err(),Failure::Policy);
            assert_eq!(t.calls(),0);
        }
        let mut t=BoxTransaction::new(binding());
        assert_eq!(t.begin("solid.box",&vec![b'x';MAX_REQUEST+1]).unwrap_err(),Failure::Quota);
    }
    #[test]
    fn timeout_host_failure_and_malformed_reply_are_fatal(){
        let mut t=BoxTransaction::new(binding());
        t.begin("solid.box",BOX).unwrap();
        t.call_started=Some(Instant::now()-MAX_CALL);
        assert_eq!(t.complete(Ok(BODY)),Err(Failure::Timeout));
        assert_eq!(t.engine_finished(true),Err(Failure::Timeout));
        let mut t=BoxTransaction::new(binding());
        t.begin("solid.box",BOX).unwrap();
        assert_eq!(t.complete(Err(Failure::Host)),Err(Failure::Host));
        let mut t=BoxTransaction::new(binding());
        t.begin("solid.box",BOX).unwrap();
        assert_eq!(t.complete(Ok(b"{}")),Err(Failure::Host));
        let mut t=BoxTransaction::new(binding());
        t.begin("solid.box",BOX).unwrap();
        assert_eq!(t.complete(Ok(&vec![b'x';MAX_REPLY+1])),Err(Failure::Quota));
    }
    #[test]
    fn rejects_nested_duplicate_reply_and_depth(){
        let mut t=BoxTransaction::new(binding());
        t.begin("solid.box",BOX).unwrap();
        t.complete(Ok(BODY)).unwrap();
        t.begin("inspect.measure",b"{}").unwrap();
        let dup=br#"{"body_count":1,"bodies":[{"name":"FixtureBody","closed":false,"closed":true,"volume_mm3":24000,"bbox":{"min":[-30,-20,-5],"max":[30,20,5]}}]}"#;
        assert_eq!(t.complete(Ok(dup)),Err(Failure::Host));
        assert!(strict_object(br#"{"a":[[[[[[[[[1]]]]]]]]]}"#).is_none());
        assert!(strict_object(br#"{"a":[1,]}"#).is_none());
        assert!(strict_object(br#"{"a":1} {}"#).is_none());
        assert!(strict_object(br#"{"a":1,"\u0061":2}"#).is_none());
        assert!(strict_object(br#" { "a" : [1,2,3], "b": true } "#).is_some());
    }
    #[test]
    fn changed_desktop_and_wrong_reopened_geometry_refused(){
        let mut t=BoxTransaction::new(binding());
        complete_fixture(&mut t);
        t.engine_finished(true).unwrap();
        let mut stale=binding();stale.revision+=1;
        assert!(matches!(t.authorize(&stale,&observed()),Err(Failure::Stale)));
        let mut t=BoxTransaction::new(binding());
        complete_fixture(&mut t);
        t.engine_finished(true).unwrap();
        let mut wrong=observed();wrong.volume_mm3=1.;
        assert!(matches!(t.authorize(&binding(),&wrong),Err(Failure::Measurement)));
    }
}

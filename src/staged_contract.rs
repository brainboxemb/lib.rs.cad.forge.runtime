//! Shared staged execution failure and strict bounded JSON, independent of geometry.
use serde_json::{Map,Value};

pub(crate) const MAX_REQUEST:usize=4096;
pub(crate) const MAX_DIM:f64=1000.0;
pub(crate) const MAX_COORD:f64=10000.0;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Failure {Policy,Quota,Timeout,Sequence,Host,Guest,Measurement,Stale}

// Bounded recursive structural decoder; serde_json parses scalar tokens.
// Reject duplicate decoded keys at every object depth, including escaped aliases.
pub(crate) fn strict_object(raw:&[u8])->Option<Map<String,Value>>{
    match strict_json(raw,8)?{Value::Object(map)=>Some(map),_=>None}
}

pub(crate) fn strict_json(raw:&[u8],max_depth:usize)->Option<Value>{
    let mut rest=std::str::from_utf8(raw).ok()?;
    let value=strict_value(&mut rest,0,max_depth)?;
    rest.trim_matches(json_ws).is_empty().then_some(value)
}

fn strict_value(rest:&mut &str,depth:usize,max_depth:usize)->Option<Value>{
    if depth>max_depth{return None;}
    *rest=rest.trim_start_matches(json_ws);
    if let Some(tail)=rest.strip_prefix('{'){
        *rest=tail.trim_start_matches(json_ws);
        let mut out=Map::new();
        if let Some(tail)=rest.strip_prefix('}'){*rest=tail;return Some(Value::Object(out));}
        loop{
            let mut key=serde_json::Deserializer::from_str(rest).into_iter::<String>();
            let name=key.next()?.ok()?;
            *rest=rest.get(key.byte_offset()..)?.trim_start_matches(json_ws).strip_prefix(':')?;
            let parsed=strict_value(rest,depth+1,max_depth)?;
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
            out.push(strict_value(rest,depth+1,max_depth)?);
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


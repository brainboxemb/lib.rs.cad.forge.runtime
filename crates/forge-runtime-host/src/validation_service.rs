//! Application-independent source diagnostic service; no stdio, UI or CAD.
use crate::SourceValidator;
use serde_json::{Value,json};

const MAX_SOURCE:usize=64*1024;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ValidationMode { Syntax, Model }

/// Validate authored source in the bounded zero-CAD runtime.
/// The result contains status and sanitized diagnostics, not raw IR or logs.
pub fn validate_source(validator:&mut SourceValidator,mode:ValidationMode,source:&str)->Value{
    if source.is_empty()||source.len()>MAX_SOURCE{
        return unavailable("unavailable","Invalid source size");
    }
    let syntax=match validator.check_syntax(source){
        Ok(row)=>row.result,
        Err(_)=>return unavailable("unavailable","Syntax validation could not complete within the isolated runtime"),
    };
    if syntax["stage"]!="syntax"{return unavailable("unavailable","Unexpected syntax result");}
    if syntax["ok"]!=true{
        if syntax["status"]=="invalid"{
            if let Some(row)=syntax["diagnostics"].as_array().and_then(|rows|rows.first()).and_then(diagnostic){
                return json!({"status":"syntax_invalid","diagnostics":[row]});
            }
        }
        return unavailable("unavailable","Syntax validation unavailable");
    }
    if mode==ValidationMode::Syntax{return json!({"status":"syntax_valid"});}
    let model=match validator.evaluate_ir(source){
        Ok(row)=>row.result,
        Err(_)=>return unavailable("model_unavailable","Isolated model validation could not complete within runtime limits"),
    };
    if model["ok"]==true&&model["ir"].is_object(){return json!({"status":"model_valid"});}
    if model["ok"]==false{
        if let Some(row)=diagnostic(&model["diagnostic"]){
            return json!({"status":"model_invalid","diagnostics":[row]});
        }
    }
    unavailable("model_unavailable","Model validation did not return a structured result")
}

fn diagnostic(value:&Value)->Option<Value>{
    let code=value["code"].as_str()?.chars().take(128).collect::<String>();
    let message=value["message"].as_str()?.chars().take(2048).collect::<String>();
    if code.is_empty()||message.is_empty(){return None;}
    let location=&value["location"];
    let local=location["path"]=="document://forge/model.py";
    let position=|key:&str|if local{location[key].as_u64().filter(|n|*n>0)}else{None};
    // Do not disclose backend details, host paths, logs or complete IR.
    Some(json!({"code":code,"message":message,"line":position("line"),"column":position("column")}))
}

fn unavailable(status:&str,message:&str)->Value{json!({"status":status,"message":message})}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn diagnostics_only_use_model_location(){
        let row=diagnostic(&json!({"code":"BAD","message":"é".repeat(3000),"details":{"private":true},
            "location":{"path":"other","line":3,"column":2}})).unwrap();
        assert_eq!(row["message"].as_str().unwrap().chars().count(),2048);
        assert!(row["line"].is_null());
        assert!(row.get("details").is_none());
        assert!(diagnostic(&json!({"message":"unknown"})).is_none());
    }
}

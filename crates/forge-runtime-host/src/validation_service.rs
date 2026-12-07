//! Application-independent source diagnostic service; no stdio, UI or CAD.
use crate::{SourceValidator,project_source::ProjectSource};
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
    validate_input(mode,Input::Source(source),|input,syntax|legacy(validator,input,syntax))
}

/// Validate the same typed immutable project manifest as the execution API.
/// No local path discovery, CAD callback or authorization occurs here.
pub fn validate_project(validator:&mut SourceValidator,mode:ValidationMode,project:&ProjectSource)->Value{
    validate_input(mode,Input::Project(project),|input,syntax|legacy(validator,input,syntax))
}

#[derive(Clone,Copy)]
enum Input<'a>{Source(&'a str),Project(&'a ProjectSource)}

fn legacy(validator:&mut SourceValidator,input:Input<'_>,syntax:bool)->Result<crate::ValidationResult,crate::ValidationError>{
    match (input,syntax){
        (Input::Source(source),true)=>validator.check_syntax(source),
        (Input::Source(source),false)=>validator.evaluate_ir(source),
        (Input::Project(project),true)=>validator.check_project_syntax(project),
        (Input::Project(project),false)=>validator.evaluate_project_ir(project),
    }
}

#[cfg(feature="execution")]
pub(crate) fn validate_unified_source(host:&mut crate::host_core::PythonHost,mode:ValidationMode,source:&str)->Value{
    validate_input(mode,Input::Source(source),|input,syntax|unified(host,input,syntax))
}
#[cfg(feature="execution")]
pub(crate) fn validate_unified_project(host:&mut crate::host_core::PythonHost,mode:ValidationMode,project:&ProjectSource)->Value{
    validate_input(mode,Input::Project(project),|input,syntax|unified(host,input,syntax))
}
#[cfg(feature="execution")]
fn unified(host:&mut crate::host_core::PythonHost,input:Input<'_>,syntax:bool)->Result<crate::ValidationResult,crate::ValidationError>{
    match input{
        Input::Source(source)=>host.validate(source.as_bytes(),syntax,false),
        Input::Project(project)=>host.validate(&project.encode(),syntax,true),
    }
}

fn validate_input<'a>(mode:ValidationMode,input:Input<'a>,mut evaluate:impl FnMut(Input<'a>,bool)->Result<crate::ValidationResult,crate::ValidationError>)->Value{
    if let Input::Source(source)=input{
        if source.is_empty()||source.len()>MAX_SOURCE{return unavailable("unavailable","Invalid source size");}
    }
    let syntax=match evaluate(input,true){
        Ok(row)=>row.result,
        Err(_)=>return unavailable("unavailable","Syntax validation could not complete within the isolated runtime"),
    };
    if syntax["stage"]!="syntax"{return unavailable("unavailable","Unexpected syntax result");}
    if syntax["ok"]!=true{
        if syntax["status"]=="invalid"{
            if let Some(row)=syntax["diagnostics"].as_array().and_then(|rows|rows.first()).and_then(|row|diagnostic(row,input)){
                return json!({"status":"syntax_invalid","diagnostics":[row]});
            }
        }
        return unavailable("unavailable","Syntax validation unavailable");
    }
    if mode==ValidationMode::Syntax{return json!({"status":"syntax_valid"});}
    let model=match evaluate(input,false){
        Ok(row)=>row.result,
        Err(_)=>return unavailable("model_unavailable","Isolated model validation could not complete within runtime limits"),
    };
    if model["ok"]==true&&model["ir"].is_object(){return json!({"status":"model_valid"});}
    if model["ok"]==false{
        if let Some(row)=diagnostic(&model["diagnostic"],input){
            return json!({"status":"model_invalid","diagnostics":[row]});
        }
    }
    unavailable("model_unavailable","Model validation did not return a structured result")
}

fn diagnostic(value:&Value,input:Input<'_>)->Option<Value>{
    let code=value["code"].as_str()?.chars().take(128).collect::<String>();
    let raw=value["message"].as_str()?;
    if code.is_empty()||raw.is_empty(){return None;}
    let location=&value["location"];
    let path=location["path"].as_str();
    let mut prefix=String::new();
    let local=match input{
        Input::Source(_)=>path==Some("document://forge/model.py"),
        Input::Project(project)=>{
            let entry=format!("document://project/{}",project.entry_path());
            if path==Some(entry.as_str()){true}else{
                if let Some(helper)=project.modules().iter().filter_map(|module|module.path())
                    .find(|helper|path==Some(format!("document://project/{helper}").as_str())){
                    prefix=format!("{helper}: ");
                }
                false
            }
        }
    };
    let message=prefix.chars().chain(raw.chars()).take(2048).collect::<String>();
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
            "location":{"path":"other","line":3,"column":2}}),Input::Source("pass")).unwrap();
        assert_eq!(row["message"].as_str().unwrap().chars().count(),2048);
        assert!(row["line"].is_null());
        assert!(row.get("details").is_none());
        assert!(diagnostic(&json!({"message":"unknown"}),Input::Source("pass")).is_none());
    }
    #[test]
    fn project_helper_coordinates_never_target_entry(){
        use crate::project_source::ProjectModule;
        let project=ProjectSource::new("entry.py".into(),"pass".into(),
            vec![ProjectModule::Module{name:"Helper".into(),source:"pass".into()}]).unwrap();
        let input=Input::Project(&project);
        let row=|path:&str|diagnostic(&json!({"code":"BAD","message":"broken",
            "location":{"path":path,"line":3,"column":2}}),input).unwrap();
        assert_eq!(row("document://project/entry.py")["line"],3);
        let helper=row("document://project/Helper.py");
        assert_eq!(helper["message"],"Helper.py: broken");
        assert!(helper["line"].is_null()&&helper["column"].is_null());
        let unknown=row("/private/host/path.py");
        assert_eq!(unknown["message"],"broken");
        assert!(unknown["line"].is_null());
    }

}

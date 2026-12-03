//! Private serial stdio adapter for one packaged, immutable validation guest.
//! No path/module selection, CAD transport, native execution or file grant.
use forge_wasmtime_probe::SourceValidator;
use serde_json::{Value,json};
use std::io::{self,BufRead,Read,Write};

const MAX_FRAME:usize=400*1024;
const MAX_SOURCE:usize=64*1024;
const GUEST:&[u8]=include_bytes!(env!("FORGE_VALIDATION_GUEST"));
const IDENTITY:&str=env!("FORGE_VALIDATION_IDENTITY");

fn main(){
    if serve().is_err(){
        eprintln!("Forge validation worker unavailable or protocol closed");
        std::process::exit(1);
    }
}

fn serve()->Result<(),String>{
    let identity:Value=serde_json::from_str(IDENTITY).map_err(string)?;
    let mut validator=SourceValidator::from_trusted_wasm(GUEST)?;
    let mut input=io::stdin().lock();
    let mut output=io::stdout().lock();
    send(&mut output,&json!({"schema":1,"kind":"ready","identity":identity}))?;
    while let Some(frame)=read_frame(&mut input)?{
        let request:Value=serde_json::from_slice(&frame).map_err(string)?;
        let obj=request.as_object().ok_or("Request must be an object")?;
        if obj.len()!=3||!obj.contains_key("request_id")||!obj.contains_key("mode")||!obj.contains_key("source"){
            return Err("Invalid request fields".into());
        }
        let id=request["request_id"].as_u64().filter(|n|*n>0).ok_or("Invalid request identity")?;
        let mode=request["mode"].as_str().filter(|s|matches!(*s,"syntax"|"model")).ok_or("Invalid mode")?;
        let source=request["source"].as_str().ok_or("Invalid source")?;
        let result=if source.is_empty()||source.len()>MAX_SOURCE{
            unavailable("unavailable","Invalid source size")
        }else{
            validate(&mut validator,mode,source)
        };
        send(&mut output,&json!({"schema":1,"kind":"result","request_id":id,"outcome":result}))?;
    }
    Ok(())
}

fn read_frame(reader:&mut impl BufRead)->Result<Option<Vec<u8>>,String>{
    let mut buffer=Vec::new();
    let count=reader.take((MAX_FRAME+1) as u64).read_until(b'\n',&mut buffer).map_err(string)?;
    if count==0{return Ok(None);}
    if count>MAX_FRAME||buffer.last()!=Some(&b'\n'){return Err("Invalid frame length".into());}
    buffer.pop();
    Ok(Some(buffer))
}

fn send(writer:&mut impl Write,value:&Value)->Result<(),String>{
    let bytes=serde_json::to_vec(value).map_err(string)?;
    if bytes.len()>MAX_FRAME{return Err("Result frame quota".into());}
    writer.write_all(&bytes).map_err(string)?;
    writer.write_all(b"\n").map_err(string)?;
    writer.flush().map_err(string)
}

fn validate(validator:&mut SourceValidator,mode:&str,source:&str)->Value{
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
    if mode=="syntax"{return json!({"status":"syntax_valid"});}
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
fn string(error:impl std::fmt::Display)->String{error.to_string()}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn rejects_partial_oversize_and_preserves_frame_boundary(){
        let mut reader=io::Cursor::new(b"{}\n{}\n");
        assert_eq!(read_frame(&mut reader).unwrap().unwrap(),b"{}");
        assert_eq!(read_frame(&mut reader).unwrap().unwrap(),b"{}");
        assert!(read_frame(&mut reader).unwrap().is_none());
        assert!(read_frame(&mut io::Cursor::new(b"{}")).is_err());
        assert!(read_frame(&mut io::Cursor::new(vec![b'x';MAX_FRAME+1])).is_err());
    }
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

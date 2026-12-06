//! Private serial stdio adapter for one packaged, immutable validation guest.
//! No path/module selection, CAD transport, native execution or file grant.
use forge_wasmtime_probe::{SourceValidator,ValidationMode,validate_source,validate_project,
    project_source::{ProjectSource,MAX_PROJECT_WIRE_BYTES}};
use serde_json::{Value,json};
use std::io::{self,BufRead,Read,Write};

const MAX_SOURCE_FRAME:usize=400*1024;
// Canonical project JSON is transported as a string, so quotes and backslashes
// can double its wire length. Reserve a bounded envelope for the request.
const MAX_FRAME:usize=2*MAX_PROJECT_WIRE_BYTES+4096;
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
    if !validator.supports_project_source(){return Err("Packaged validator lacks project source support".into());}
    let mut input=io::stdin().lock();
    let mut output=io::stdout().lock();
    send(&mut output,&json!({"schema":1,"kind":"ready","identity":identity}))?;
    while let Some(frame)=read_frame(&mut input)?{
        let request:Value=serde_json::from_slice(&frame).map_err(string)?;
        let obj=request.as_object().ok_or("Request must be an object")?;
        if obj.len()!=3||!obj.contains_key("request_id")||!obj.contains_key("mode")||
            (obj.contains_key("source")==obj.contains_key("project")){
            return Err("Invalid request fields".into());
        }
        let id=request["request_id"].as_u64().filter(|n|*n>0).ok_or("Invalid request identity")?;
        let mode=match request["mode"].as_str(){
            Some("syntax")=>ValidationMode::Syntax,
            Some("model")=>ValidationMode::Model,
            _=>return Err("Invalid mode".into()),
        };
        let result=if let Some(source)=obj.get("source"){
            if frame.len()+1>MAX_SOURCE_FRAME{return Err("Invalid source frame length".into());}
            let source=source.as_str().ok_or("Invalid source")?;
            validate_source(&mut validator,mode,source)
        }else{
            let raw=obj["project"].as_str().ok_or("Invalid project input")?;
            match ProjectSource::decode(raw.as_bytes()){
                Ok(project)=>validate_project(&mut validator,mode,&project),
                Err(_)=>json!({"status":"unavailable","message":"Invalid project source manifest"}),
            }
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
    if bytes.len()>MAX_SOURCE_FRAME{return Err("Result frame quota".into());}
    writer.write_all(&bytes).map_err(string)?;
    writer.write_all(b"\n").map_err(string)?;
    writer.flush().map_err(string)
}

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
}

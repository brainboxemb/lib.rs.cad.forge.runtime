//! Fixed WAT only: qualify the host-memory/command boundary without Python or CAD.
#[path="../../../../src/staged_box.rs"]
mod staged_box;
use staged_box::{BoxTransaction,DesktopBinding,Failure,ReopenedBox,StageCommand};
use serde_json::{Value,json};
use std::{fs,ops::Range,path::Path};
#[path="staged_python/mod.rs"]
mod staged_python;
use wasmtime::{Caller,Config,Engine,ExternType,Linker,Module,Store,StoreLimits,StoreLimitsBuilder,ValType};

const INPUT_MAX:u32=4096;
const OUTPUT_MAX:u32=65536;
const FUEL:u64=100_000;
const PAGE:usize=65536;
const BOX:&[u8]=br#"{"length":60,"width":40,"height":10,"corner":[-30,-20,-5],"body_name":"FixtureBody","operation":"new"}"#;
const BODY:&[u8]=br#"{"created_bodies":["FixtureBody"],"changed_bodies":[],"removed_bodies":[],"bodies":["FixtureBody"]}"#;
const MEASURE:&[u8]=br#"{"body_count":1,"bodies":[{"name":"FixtureBody","closed":true,"volume_mm3":24000,"bbox":{"min":[-30,-20,-5],"max":[30,20,5]}}]}"#;

struct State{
    policy:BoxTransaction,
    limits:StoreLimits,
    peer_calls:usize,
    host_failure:bool,
    attempts:usize,
    delivered:usize,
}

fn main(){
    let args:Vec<_>=std::env::args_os().skip(1).collect();
    assert!(args.len()==1 || args.len()==2,"trusted evidence path [fixed Python module]");
    let path=&args[0];
    let mut report=json!({"result":"failed","scope":if args.len()==1{"fixed WAT synthetic peer only"}else{"fixed Python synthetic peer only"},"cases":[]});
    let result=if args.len()==1{qualify(&mut report)}else{
        thread_on_stack(Path::new(&args[1]),&mut report)
    };
    if let Err(error)=&result{report["error"]=json!(error);}else{report["result"]=json!("passed");}
    fs::write(Path::new(&path),serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    if let Err(error)=result{eprintln!("{error}");std::process::exit(1);}
}

fn thread_on_stack(module:&Path,report:&mut Value)->Result<(),String>{
    let path=module.to_path_buf();
    let (result,evidence)=std::thread::Builder::new().stack_size(32*1024*1024).spawn(move||{
        let mut evidence=json!({"result":"failed","scope":"fixed Python synthetic peer only","cases":[]});
        let result=staged_python::qualify(&path,&mut evidence);
        (result,evidence)
    }).map_err(string)?.join().map_err(|_|"Fixed Python host thread panicked".to_owned())?;
    *report=evidence;
    result
}

fn qualify(report:&mut Value)->Result<(),String>{
    let mut cfg=Config::new();
    cfg.consume_fuel(true).wasm_multi_memory(false).wasm_memory64(false);
    let engine=Engine::new(&cfg).map_err(string)?;
    let mut linker=Linker::new(&engine);
    linker.func_wrap("forge_stage","call",callback).map_err(string)?;
    let call=|id:u32,p:u32,len:u32,out:u32,cap:u32|format!("i32.const {id} i32.const {p} i32.const {len} i32.const {out} i32.const {cap} call $call drop");
    let box_call=call(1,0,BOX.len() as u32,8192,4096);
    let measure_call=call(2,4096,2,16384,4096);
    let checked=|id:u32,p:u32,len:u32,out:u32,cap:u32,expected:usize|
        format!("i32.const {id} i32.const {p} i32.const {len} i32.const {out} i32.const {cap} call $call i32.const {expected} i32.ne if unreachable end");
    let good=format!("{} {} i32.const 0",checked(1,0,BOX.len() as u32,8192,4096,BODY.len()),
        checked(2,4096,2,16384,4096,MEASURE.len()));
    let duplicate=br#"{"length":60,"length":60}"#;
    let cases:Vec<(&str,&[u8],String,bool,usize,Option<Failure>,bool,bool)>=vec![
        ("success",BOX,good.clone(),false,2,None,false,false),
        ("unknown-command",BOX,format!("{} i32.const 0",call(3,0,2,8192,4096)),false,0,Some(Failure::Policy),false,false),
        ("oob-input",BOX,format!("{} i32.const 0",call(1,65535,2,8192,4096)),false,0,Some(Failure::Policy),false,false),
        ("overflow-input",BOX,format!("{} i32.const 0",call(1,u32::MAX,10,8192,4096)),false,0,Some(Failure::Policy),false,false),
        ("oob-output",BOX,format!("{} i32.const 0",call(1,0,BOX.len() as u32,65535,4096)),false,0,Some(Failure::Policy),false,false),
        ("oversize-input",BOX,format!("{} i32.const 0",call(1,0,INPUT_MAX+1,8192,4096)),false,0,Some(Failure::Quota),false,false),
        ("oversize-output",BOX,format!("{} i32.const 0",call(1,0,BOX.len() as u32,8192,OUTPUT_MAX+1)),false,0,Some(Failure::Quota),false,false),
        ("overlap",BOX,format!("{} i32.const 0",call(1,0,BOX.len() as u32,1,4096)),false,0,Some(Failure::Policy),false,false),
        ("short-output",BOX,format!("{} i32.const 0",call(1,0,BOX.len() as u32,8192,1)),false,0,Some(Failure::Quota),false,false),
        ("malformed",b"{",format!("{} i32.const 0",call(1,0,1,8192,4096)),false,0,Some(Failure::Policy),false,false),
        ("duplicate",duplicate,format!("{} i32.const 0",call(1,0,duplicate.len() as u32,8192,4096)),false,0,Some(Failure::Policy),false,false),
        ("excess-call",BOX,format!("{box_call} {measure_call} {measure_call} i32.const 0"),false,2,Some(Failure::Quota),false,false),
        ("host-failure",BOX,format!("{box_call} {measure_call} i32.const 0"),true,1,Some(Failure::Host),false,false),
        ("guest-trap",BOX,format!("{box_call} unreachable"),false,1,Some(Failure::Guest),false,false),
        ("forged-success",BOX,"i32.const 0".into(),false,0,Some(Failure::Sequence),false,false),
        ("stale-binding",BOX,good.clone(),false,2,Some(Failure::Stale),true,false),
        ("wrong-measurement",BOX,good.clone(),false,2,Some(Failure::Measurement),false,true),
        ("fresh-recovery",BOX,good,false,2,None,false,false),
    ];
    // Real Wasmtime import inventory check; no ambient imports are linked.
    let bad=Module::new(&engine,r#"(module (import "wasi_snapshot_preview1" "fd_write" (func)))"#).map_err(string)?;
    if check_abi(&bad).is_ok(){return Err("Unexpected import accepted".into());}
    report["unexpected_import_denied"]=json!(true);
    for (name,request,program,host_failure,calls,expected,stale,wrong) in cases{
        let text=module_text(request,&program);
        let module=Module::new(&engine,text).map_err(string)?;
        check_abi(&module)?;
        let mut store=Store::new(&engine,State{policy:BoxTransaction::new(binding()),peer_calls:0,host_failure,attempts:0,delivered:0,
            limits:StoreLimitsBuilder::new().memory_size(PAGE).memories(1).instances(1).tables(0).trap_on_grow_failure(true).build()});
        store.limiter(|s|&mut s.limits);
        store.set_fuel(FUEL).map_err(string)?;
        let instance=linker.instantiate(&mut store,&module).map_err(string)?;
        let run=instance.get_typed_func::<(),i32>(&mut store,"run").map_err(string)?;
        let status=run.call(&mut store,());
        let guest_success=matches!(status,Ok(0));
        // Verify actual returned guest-memory bytes, including unchanged zeroed
        // reply buffers on rejected preflight and synthetic host failure.
        let memory=instance.get_memory(&mut store,"memory").ok_or("Missing fixture memory")?;
        let observed=memory.data(&store);
        for (offset,reply,written) in [(8192,BODY,calls>=1 && !host_failure),
                                      (16384,MEASURE,calls==2 && !host_failure)]{
            let area=observed.get(offset..offset+4096).ok_or("Missing reply area")?;
            if written{
                if &area[..reply.len()]!=reply || area[reply.len()..].iter().any(|b|*b!=0){
                    return Err(format!("{name}: actual response bytes mismatch"));
                }
            }else if area.iter().any(|b|*b!=0){
                return Err(format!("{name}: rejected response modified memory"));
            }
        }
        let state=store.data_mut();
        let finished=state.policy.engine_finished(guest_success);
        let mut current=binding();if stale{current.revision+=1;}
        let mut observed=reopened();if wrong{observed.volume_mm3=1.0;}
        let permit=finished.and_then(|_|state.policy.authorize(&current,&observed));
        let authorized=permit.as_ref().is_ok_and(|p|p.binding()==&current);
        if authorized != expected.is_none() || state.peer_calls!=calls || state.policy.failure()!=expected{
            return Err(format!("{name}: unexpected outcome authorized={authorized}, calls={}, failure={:?}",state.peer_calls,state.policy.failure()));
        }
        let row=json!({"name":name,"authorized":authorized,"peer_calls":state.peer_calls,
            "policy_calls":state.policy.calls(),"charged_bytes":state.policy.bytes(),
            "guest_success":guest_success,"reply_bytes_verified":true,"failure":state.policy.failure().map(|f|format!("{f:?}"))});
        report["cases"].as_array_mut().unwrap().push(row);
        println!("Fixed staging ABI verified: {name}");
    }
    Ok(())
}

fn callback(mut caller:Caller<'_,State>,id:u32,ptr:u32,len:u32,out:u32,cap:u32)->i32{
    caller.data_mut().attempts+=1;
    if caller.data().policy.failure().is_some(){return -1;}
    if len==0 || len>INPUT_MAX || cap==0 || cap>OUTPUT_MAX{return deny(&mut caller,Failure::Quota);}
    let Some(mem)=caller.get_export("memory").and_then(|e|e.into_memory()) else{return deny(&mut caller,Failure::Policy);};
    let size=mem.data_size(&caller);
    let (Some(input),Some(output))=(range(ptr,len,size),range(out,cap,size)) else{return deny(&mut caller,Failure::Policy);};
    if input.start<output.end && output.start<input.end{return deny(&mut caller,Failure::Policy);}
    let (name,reply)=match id{1=>("solid.box",BODY),2=>("inspect.measure",MEASURE),_=>return deny(&mut caller,Failure::Policy)};
    if reply.len()>cap as usize{return deny(&mut caller,Failure::Quota);}
    // All lengths and both ranges are verified before any host-side action.
    let mut bytes=vec![0;len as usize];
    if mem.read(&caller,input.start,&mut bytes).is_err(){return deny(&mut caller,Failure::Policy);}
    let Ok((command,_deadline))=caller.data_mut().policy.begin(name,&bytes) else{return -1;};
    if !matches!((id,command),(1,StageCommand::Box(_))|(2,StageCommand::Measure)){
        return deny(&mut caller,Failure::Policy);
    }
    let state=caller.data_mut();
    state.peer_calls+=1;
    if state.host_failure{
        let _=state.policy.complete(Err(Failure::Host));
        return -1;
    }
    if state.policy.complete(Ok(reply)).is_err(){return -1;}
    if mem.write(&mut caller,output.start,reply).is_err(){return deny(&mut caller,Failure::Host);}
    caller.data_mut().delivered+=1;
    reply.len() as i32
}

fn deny(caller:&mut Caller<'_,State>,reason:Failure)->i32{
    caller.data_mut().policy.abort(reason);
    -1
}

fn range(ptr:u32,len:u32,size:usize)->Option<Range<usize>>{
    let start=ptr as usize;
    let end=ptr.checked_add(len)? as usize;
    (end<=size).then_some(start..end)
}

fn check_import(module:&Module)->Result<(),String>{
    let imports:Vec<_>=module.imports().collect();
    if imports.len()!=1 || imports[0].module()!="forge_stage" || imports[0].name()!="call"{return Err("Unexpected import inventory".into());}
    let ExternType::Func(ty)=imports[0].ty() else{return Err("Unexpected import type".into());};
    if ty.params().count()!=5 || !ty.params().all(|t|matches!(t,ValType::I32))
        || ty.results().count()!=1 || !ty.results().all(|t|matches!(t,ValType::I32)){return Err("Unexpected callback signature".into());}
    Ok(())
}

fn check_abi(module:&Module)->Result<(),String>{
    check_import(module)?;
    let exports:Vec<_>=module.exports().collect();
    if exports.len()!=2{return Err("Unexpected export count".into());}
    let mem=exports.iter().find(|e|e.name()=="memory").ok_or("Missing memory")?;
    let ExternType::Memory(mem)=mem.ty() else{return Err("Wrong memory export".into());};
    if mem.is_64() || mem.is_shared() || mem.minimum()!=1 || mem.maximum()!=Some(1){return Err("Unexpected memory type".into());}
    let run=exports.iter().find(|e|e.name()=="run").ok_or("Missing run")?;
    let ExternType::Func(run)=run.ty() else{return Err("Wrong run export".into());};
    if run.params().count()!=0 || run.results().count()!=1 || !run.results().all(|v|matches!(v,ValType::I32)){return Err("Unexpected run signature".into());}
    Ok(())
}

fn module_text(request:&[u8],program:&str)->String{
    let bytes=request.iter().map(|b|format!("\\{b:02x}")).collect::<String>();
    format!(r#"(module
        (import "forge_stage" "call" (func $call (param i32 i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 1 1)
        (data (i32.const 0) "{bytes}")
        (data (i32.const 4096) "{{}}")
        (func (export "run") (result i32) {program}))"#)
}

fn binding()->DesktopBinding{DesktopBinding{document_id:"fixed-original".into(),revision:7}}
fn reopened()->ReopenedBox{ReopenedBox{body_count:1,closed:true,body_name:"FixtureBody".into(),volume_mm3:24000.,min:[-30.,-20.,-5.],max:[30.,20.,5.]}}
fn string(e:impl std::fmt::Display)->String{e.to_string()}

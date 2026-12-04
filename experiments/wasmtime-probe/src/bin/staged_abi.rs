//! Fixed WAT only: qualify the host-memory/command boundary without Python or CAD.
use forge_wasmtime_probe::{staged_box::{BoxTransaction,DesktopBinding,Failure,ReopenedBox,StageCommand},
    staging::{State,StagePeer,callback,check_import,INPUT_MAX,OUTPUT_MAX}};
use serde_json::{Value,json};
use std::{fs,path::Path,time::Duration};
#[path="staged_python/mod.rs"]
mod staged_python;
use wasmtime::{Config,Engine,ExternType,Linker,Module,Store,StoreLimitsBuilder,ValType};

const FUEL:u64=100_000;
const PAGE:usize=65536;
const BOX:&[u8]=br#"{"length":60,"width":40,"height":10,"corner":[-30,-20,-5],"body_name":"FixtureBody","operation":"new"}"#;
const BODY:&[u8]=br#"{"created_bodies":["FixtureBody"],"changed_bodies":[],"removed_bodies":[],"bodies":["FixtureBody"]}"#;
const MEASURE:&[u8]=br#"{"body_count":1,"bodies":[{"name":"FixtureBody","closed":true,"volume_mm3":24000,"bbox":{"min":[-30,-20,-5],"max":[30,20,5]}}]}"#;

struct SyntheticPeer{host_failure:bool}
impl StagePeer for SyntheticPeer{
    fn call(&mut self,command:StageCommand,_remaining:Duration)->Result<Vec<u8>,Failure>{
        if self.host_failure{return Err(Failure::Host);}
        Ok(match command{StageCommand::Box(_)=>BODY,StageCommand::Measure=>MEASURE,
            StageCommand::AddLength(_)|StageCommand::ParametricBox(_)|StageCommand::Hole(_)=>return Err(Failure::Policy)}.to_vec())
    }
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
    linker.func_wrap("forge_stage","call",callback::<SyntheticPeer>).map_err(string)?;
    // Fixture-only offsets; these are not runtime command IDs.
    let name=|label:&str|match label{
        "solid.box"=>(32768,9),
        "inspect.measure"=>(32832,15),
        "document.open"=>(32896,13),
        _=>panic!("Unknown fixture label"),
    };
    let raw_call=|n:u32,nlen:u32,p:u32,len:u32,out:u32,cap:u32|format!("i32.const {n} i32.const {nlen} i32.const {p} i32.const {len} i32.const {out} i32.const {cap} call $call drop");
    let call=|label:&str,p:u32,len:u32,out:u32,cap:u32|{
        let (n,nlen)=name(label);raw_call(n,nlen,p,len,out,cap)
    };
    let box_call=call("solid.box",0,BOX.len() as u32,8192,4096);
    let measure_call=call("inspect.measure",4096,2,16384,4096);
    let checked=|label:&str,p:u32,len:u32,out:u32,cap:u32,expected:usize|{
        let (n,nlen)=name(label);
        format!("i32.const {n} i32.const {nlen} i32.const {p} i32.const {len} i32.const {out} i32.const {cap} call $call i32.const {expected} i32.ne if unreachable end")
    };
    let good=format!("{} {} i32.const 0",checked("solid.box",0,BOX.len() as u32,8192,4096,BODY.len()),
        checked("inspect.measure",4096,2,16384,4096,MEASURE.len()));
    let duplicate=br#"{"length":60,"length":60}"#;
    let cases:Vec<(&str,&[u8],String,bool,usize,Option<Failure>,bool,bool)>=vec![
        ("success",BOX,good.clone(),false,2,None,false,false),
        ("unknown-command",BOX,format!("{} i32.const 0",call("document.open",0,2,8192,4096)),false,0,Some(Failure::Policy),false,false),
        ("oob-input",BOX,format!("{} i32.const 0",call("solid.box",65535,2,8192,4096)),false,0,Some(Failure::Policy),false,false),
        ("overflow-input",BOX,format!("{} i32.const 0",call("solid.box",u32::MAX,10,8192,4096)),false,0,Some(Failure::Policy),false,false),
        ("oob-output",BOX,format!("{} i32.const 0",call("solid.box",0,BOX.len() as u32,65535,4096)),false,0,Some(Failure::Policy),false,false),
        ("oversize-input",BOX,format!("{} i32.const 0",call("solid.box",0,INPUT_MAX+1,8192,4096)),false,0,Some(Failure::Quota),false,false),
        ("oversize-output",BOX,format!("{} i32.const 0",call("solid.box",0,BOX.len() as u32,8192,OUTPUT_MAX+1)),false,0,Some(Failure::Quota),false,false),
        ("overlap",BOX,format!("{} i32.const 0",call("solid.box",0,BOX.len() as u32,1,4096)),false,0,Some(Failure::Policy),false,false),
        ("short-output",BOX,format!("{} i32.const 0",call("solid.box",0,BOX.len() as u32,8192,1)),false,0,Some(Failure::Quota),false,false),
        ("malformed",b"{",format!("{} i32.const 0",call("solid.box",0,1,8192,4096)),false,0,Some(Failure::Policy),false,false),
        ("duplicate",duplicate,format!("{} i32.const 0",call("solid.box",0,duplicate.len() as u32,8192,4096)),false,0,Some(Failure::Policy),false,false),
        ("excess-call",BOX,format!("{box_call} {measure_call} {measure_call} i32.const 0"),false,2,Some(Failure::Quota),false,false),
        ("host-failure",BOX,format!("{box_call} {measure_call} i32.const 0"),true,1,Some(Failure::Host),false,false),
        ("guest-trap",BOX,format!("{box_call} unreachable"),false,1,Some(Failure::Guest),false,false),
        ("forged-success",BOX,"i32.const 0".into(),false,0,Some(Failure::Sequence),false,false),
        ("stale-binding",BOX,good.clone(),false,2,Some(Failure::Stale),true,false),
        ("wrong-measurement",BOX,good.clone(),false,2,Some(Failure::Measurement),false,true),
        ("empty-name",BOX,format!("{} i32.const 0",raw_call(32768,0,0,2,8192,4096)),false,0,Some(Failure::Quota),false,false),
        ("oversize-name",BOX,format!("{} i32.const 0",raw_call(32768,65,0,2,8192,4096)),false,0,Some(Failure::Quota),false,false),
        ("overflow-name",BOX,format!("{} i32.const 0",raw_call(u32::MAX,9,0,2,8192,4096)),false,0,Some(Failure::Policy),false,false),
        ("oob-name",BOX,format!("{} i32.const 0",raw_call(65535,9,0,2,8192,4096)),false,0,Some(Failure::Policy),false,false),
        ("invalid-name-utf8",BOX,format!("{} i32.const 0",raw_call(32960,1,0,2,8192,4096)),false,0,Some(Failure::Policy),false,false),
        ("name-input-overlap",BOX,format!("{} i32.const 0",raw_call(0,9,0,2,8192,4096)),false,0,Some(Failure::Policy),false,false),
        ("name-output-overlap",BOX,format!("{} i32.const 0",raw_call(32768,9,0,2,32768,4096)),false,0,Some(Failure::Policy),false,false),
        ("fresh-recovery",BOX,good,false,2,None,false,false),
    ];
    // Real Wasmtime import inventory check; no ambient imports are linked.
    let bad=Module::new(&engine,r#"(module (import "wasi_snapshot_preview1" "fd_write" (func)))"#).map_err(string)?;
    if check_abi(&bad).is_ok(){return Err("Unexpected import accepted".into());}
    report["unexpected_import_denied"]=json!(true);
    let old=Module::new(&engine,r#"(module (import "forge_stage" "call" (func (param i32 i32 i32 i32 i32) (result i32))))"#).map_err(string)?;
    if check_import(&old).is_ok(){return Err("Obsolete numeric callback ABI accepted".into());}
    report["numeric_abi_denied"]=json!(true);
    for (name,request,program,host_failure,calls,expected,stale,wrong) in cases{
        let text=module_text(request,&program);
        let module=Module::new(&engine,text).map_err(string)?;
        check_abi(&module)?;
        let mut store=Store::new(&engine,State::new(BoxTransaction::new(binding()),SyntheticPeer{host_failure},
            StoreLimitsBuilder::new().memory_size(PAGE).memories(1).instances(1).tables(0).trap_on_grow_failure(true).build()));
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
        (import "forge_stage" "call" (func $call (param i32 i32 i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 1 1)
        (data (i32.const 0) "{bytes}")
        (data (i32.const 4096) "{{}}")
        (data (i32.const 32768) "solid.box")
        (data (i32.const 32832) "inspect.measure")
        (data (i32.const 32896) "document.open")
        (data (i32.const 32960) "\ff")
        (func (export "run") (result i32) {program}))"#)
}

fn binding()->DesktopBinding{DesktopBinding{document_id:"fixed-original".into(),revision:7}}
fn reopened()->ReopenedBox{ReopenedBox{body_count:1,closed:true,body_name:"FixtureBody".into(),volume_mm3:24000.,min:[-30.,-20.,-5.],max:[30.,20.,5.]}}
fn string(e:impl std::fmt::Display)->String{e.to_string()}

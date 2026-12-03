//! Fixed-fixture-only experimental Wasmtime host. No WASI or CAD linker.
use serde_json::{Value,json};
use std::{fs, path::Path, sync::mpsc, thread, time::{Duration,Instant}};
use wasmtime::{Config,Engine,ExternType,Instance,Module,Store,StoreLimits,StoreLimitsBuilder,Trap};

const FUEL: u64 = 10_000_000_000;
const MEMORY: usize = 256 * 1024 * 1024;
const MAX_RESULT: usize = 2 * 1024 * 1024;
const STACK: usize = 16 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(15);

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let capabilities=args.len()==4 && args[3]=="--capabilities";
    assert!(args.len()==3 || capabilities, "trusted harness: module reference evidence [--capabilities]");
    let result = thread::Builder::new().name("fixed-wasmtime-probe".into())
        .stack_size(32 * 1024 * 1024).spawn(move || {
            run(Path::new(&args[0]), Path::new(&args[1]), Path::new(&args[2]), capabilities)
        }).unwrap().join().unwrap();
    if let Err(message) = result { eprintln!("{message}"); std::process::exit(1); }
}

fn run(module_path: &Path, reference_path: &Path, evidence_path: &Path, capabilities:bool) -> Result<(),String> {
    let mut evidence = json!({"engine":"wasmtime 48.0.10","result":"failed",
        "limits":{"fuel":FUEL,"memory_bytes":MEMORY,"wasm_stack_bytes":STACK,
            "timeout_ms":TIMEOUT.as_millis(),"table_elements":10000,"instances":1},
        "cases":[],"canaries":[]});
    let result = qualify(module_path,reference_path,evidence_path,&mut evidence,capabilities);
    match &result { Ok(()) => evidence["result"]=json!("passed"), Err(error) => evidence["error"]=json!(error) }
    fs::write(evidence_path,serde_json::to_vec_pretty(&evidence).unwrap()).map_err(string)?;
    result
}

fn qualify(module_path: &Path, reference_path: &Path, evidence_path: &Path, evidence: &mut Value, capabilities:bool) -> Result<(),String> {
    let mut config = Config::new();
    config.consume_fuel(true).epoch_interruption(true).max_wasm_stack(STACK)
        .async_stack_size(32 * 1024 * 1024)
        .wasm_multi_memory(false).wasm_memory64(false);
    let engine = Engine::new(&config).map_err(string)?;
    let references: Value = serde_json::from_slice(&fs::read(reference_path).map_err(string)?).map_err(string)?;
    let cases = references["cases"].as_array().ok_or("Missing fixture array")?;
    if cases.len()!=40 { return Err("Expected exact 40 fixtures".into()); }
    let extras:&[Value]=match (capabilities,references.get("capability_cases")) {
        (false,None)=>&[],
        (true,Some(Value::Array(rows))) if rows.len()==1 && rows[0]["name"]=="python_host_capabilities" && rows[0]["kind"]=="ast"=>rows,
        _=>return Err("Unexpected fixed capability fixture set".into()),
    };
    evidence["capability_mode"]=json!(capabilities);
    let bytes = fs::read(module_path).map_err(string)?;
    if bytes.len()>80*1024*1024 { return Err("Fixed module exceeds expected build bound".into()); }
    evidence["phase"]=json!("compile");
    checkpoint(evidence_path,evidence)?;
    eprintln!("Compiling fixed guest: {} bytes",bytes.len());
    let started = Instant::now();
    let module=Module::new(&engine,&bytes).map_err(string)?;
    evidence["compile_ms"]=json!(started.elapsed().as_millis());
    eprintln!("Fixed guest compiled in {} ms",started.elapsed().as_millis());
    check_abi(&module)?;
    evidence["imports"]=json!([]);
    evidence["exports"]=json!(module.exports().map(|e|e.name().to_owned()).collect::<Vec<_>>());
    for (index,case) in cases.iter().chain(extras.iter()).enumerate() {
        let name=case["name"].as_str().ok_or("Missing fixture name")?;
        evidence["phase"]=json!("fixture");
        evidence["current_fixture"]=json!(name);
        checkpoint(evidence_path,evidence)?;
        let started=Instant::now();
        let mut store=store(&engine,FUEL,MEMORY)?;
        let result=watchdog(&engine,TIMEOUT,|| fixture(&module,&mut store,index as u32));
        let remaining=store.get_fuel().map_err(string)?;
        let mut row=json!({"name":name,"fuel_used":FUEL-remaining,"milliseconds":started.elapsed().as_millis()});
        match result {
            Ok((value,memory)) => { row["result"]=value; row["memory_bytes"]=json!(memory); }
            Err(error) => { row["error"]=json!(error); evidence["cases"].as_array_mut().unwrap().push(row); return Err(format!("{name}: {error}")); }
        }
        evidence["cases"].as_array_mut().unwrap().push(row);
        checkpoint(evidence_path,evidence)?;
        println!("Wasmtime fixture completed: {name}");
    }
    evidence["phase"]=json!("canaries");
    evidence.as_object_mut().expect("evidence object").remove("current_fixture");
    checkpoint(evidence_path,evidence)?;
    canaries(&engine,evidence)?;
    evidence["phase"]=json!("complete");
    Ok(())
}

fn checkpoint(path:&Path,evidence:&Value)->Result<(),String>{
    // Retain the last complete report even if the outer process deadline kills the host.
    let temporary=path.with_extension("checkpoint");
    fs::write(&temporary,serde_json::to_vec_pretty(evidence).map_err(string)?).map_err(string)?;
    fs::rename(temporary,path).map_err(string)
}

fn check_abi(module: &Module) -> Result<(),String> {
    if module.imports().next().is_some() { return Err("Unexpected WASM imports".into()); }
    let mut names=Vec::new();
    for export in module.exports() {
        let valid=match (export.name(),export.ty()) {
            ("memory",ExternType::Memory(mem)) => !mem.is_64() && !mem.is_shared() && mem.maximum().is_some_and(|p|p<=4096),
            ("forge_fixed_fixture"|"forge_fixed_result_len"|"forge_fixed_result_ptr",ExternType::Func(_)) => true,
            _ => false,
        };
        if !valid { return Err(format!("Unexpected export: {}",export.name())); }
        names.push(export.name().to_owned());
    }
    names.sort();
    if names != ["forge_fixed_fixture","forge_fixed_result_len","forge_fixed_result_ptr","memory"] {
        return Err("Incomplete fixed ABI".into());
    }
    Ok(())
}

fn fixture(module:&Module, store:&mut Store<StoreLimits>, index:u32)->Result<(Value,usize),String> {
    let instance=Instance::new(&mut *store,module,&[]).map_err(string)?;
    let call=instance.get_typed_func::<(u32,u32),u32>(&mut *store,"forge_fixed_fixture").map_err(string)?;
    let pointer=instance.get_typed_func::<(),u32>(&mut *store,"forge_fixed_result_ptr").map_err(string)?;
    let length=instance.get_typed_func::<(),u32>(&mut *store,"forge_fixed_result_len").map_err(string)?;
    let mut seed=0;
    while seed==0 { let mut bytes=[0;4]; getrandom::fill(&mut bytes).map_err(string)?; seed=u32::from_le_bytes(bytes); }
    let status=call.call(&mut *store,(index,seed)).map_err(string)?;
    let length=length.call(&mut *store,()).map_err(string)? as usize;
    let pointer=pointer.call(&mut *store,()).map_err(string)? as usize;
    let memory=instance.get_memory(&mut *store,"memory").ok_or("Missing memory")?;
    let size=memory.data_size(&*store);
    let end=pointer.checked_add(length).filter(|end| *end<=size).ok_or("Result outside guest memory")?;
    if length>MAX_RESULT { return Err("Result exceeds host limit".into()); }
    let data=memory.data(&*store).get(pointer..end).ok_or("Invalid result range")?;
    let result:Value=serde_json::from_slice(data).map_err(string)?;
    if status!=0 { return Err(format!("Guest status {status}: {result}")); }
    if call.call(&mut *store,(index,seed)).map_err(string)?!=1 { return Err("Guest accepted reuse".into()); }
    Ok((result,size))
}

fn store(engine:&Engine,fuel:u64,memory:usize)->Result<Store<StoreLimits>,String>{
    let limits=StoreLimitsBuilder::new().memory_size(memory).table_elements(10000)
        .instances(1).tables(1).memories(1).trap_on_grow_failure(true).build();
    let mut store=Store::new(engine,limits);
    store.limiter(|limits|limits);
    store.set_fuel(fuel).map_err(string)?;
    store.set_epoch_deadline(1);
    store.epoch_deadline_trap();
    Ok(store)
}

fn watchdog<T>(engine:&Engine,timeout:Duration,work:impl FnOnce()->T)->T{
    let (done,receiver)=mpsc::channel::<()>();
    let tick=engine.clone();
    let watcher=thread::spawn(move || {
        if matches!(receiver.recv_timeout(timeout),Err(mpsc::RecvTimeoutError::Timeout)) { tick.increment_epoch(); }
    });
    let result=work();
    let _=done.send(());
    watcher.join().expect("watchdog thread failed");
    result
}

fn canaries(engine:&Engine,evidence:&mut Value)->Result<(),String>{
    let loop_module=Module::new(engine,r#"(module (func (export "run") (loop br 0)))"#).map_err(string)?;
    let recursive=Module::new(engine,r#"(module (func $r (export "run") (result i32) call $r i32.const 1 i32.add))"#).map_err(string)?;
    for (name,module,fuel,timeout,expected) in [
        ("fuel",&loop_module,10_000,TIMEOUT,Trap::OutOfFuel),
        ("epoch",&loop_module,u64::MAX,Duration::from_millis(50),Trap::Interrupt),
    ] {
        let mut store=store(engine,fuel,MEMORY)?;
        let instance=Instance::new(&mut store,module,&[]).map_err(string)?;
        let f=instance.get_typed_func::<(),()>(&mut store,"run").map_err(string)?;
        let started=Instant::now();
        let error=watchdog(engine,timeout,|| f.call(&mut store,())).expect_err("Canary unexpectedly succeeded");
        let trap=error.downcast_ref::<Trap>();
        if trap!=Some(&expected) {return Err(format!("Wrong {name} trap: {error:#}"));}
        evidence["canaries"].as_array_mut().unwrap().push(json!({"name":name,"trap":format!("{expected:?}"),"milliseconds":started.elapsed().as_millis()}));
    }
    let mut state=store(engine,FUEL,MEMORY)?;
    let instance=Instance::new(&mut state,&recursive,&[]).map_err(string)?;
    let function=instance.get_typed_func::<(),i32>(&mut state,"run").map_err(string)?;
    let error=watchdog(engine,TIMEOUT,|| function.call(&mut state,())).expect_err("Stack canary succeeded");
    if error.downcast_ref::<Trap>()!=Some(&Trap::StackOverflow){return Err(format!("Wrong stack trap: {error:#}"));}
    evidence["canaries"].as_array_mut().unwrap().push(json!({"name":"stack","trap":"StackOverflow"}));
    let module=Module::new(engine,r#"(module (memory (export "memory") 1) (func (export "run") (result i32) i32.const 2 memory.grow))"#).map_err(string)?;
    let mut state=store(engine,FUEL,65536)?;
    let instance=Instance::new(&mut state,&module,&[]).map_err(string)?;
    let f=instance.get_typed_func::<(),i32>(&mut state,"run").map_err(string)?;
    let error=watchdog(engine,TIMEOUT,||f.call(&mut state,())).expect_err("Memory grow accepted");
    let memory=instance.get_memory(&mut state,"memory").ok_or("Missing canary memory")?;
    if memory.data_size(&state)!=65536 || !format!("{error:#}").contains("grow"){return Err(format!("Wrong memory denial: {error:#}"));}
    evidence["canaries"].as_array_mut().unwrap().push(json!({"name":"memory","error":format!("{error:#}"),"memory_bytes":65536}));
    let imported=Module::new(engine,r#"(module (import "ambient" "forbidden" (func)))"#).map_err(string)?;
    if check_abi(&imported).is_ok() { return Err("Import admitted".into()); }
    evidence["canaries"].as_array_mut().unwrap().push(json!({"name":"import","denied":true}));
    Ok(())
}

fn string(error:impl std::fmt::Display)->String{error.to_string()}

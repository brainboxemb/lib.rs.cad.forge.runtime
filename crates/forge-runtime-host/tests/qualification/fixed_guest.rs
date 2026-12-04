//! Experimental Wasmtime host: fixed fixtures and bounded compile-only source input. No WASI or CAD linker.
use forge_wasmtime_probe::{checkpoint,qualify_source_input,policy::{FUEL,MEMORY,MAX_RESULT,STACK,TIMEOUT,store,watchdog,string}};
use serde_json::{Value,json};
use std::{fs, path::Path, thread, time::{Duration,Instant}};
use wasmtime::{Config,Engine,ExternType,Instance,Module,Store,StoreLimits,Trap};

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len()==3 && args[0]=="--compare-compiler" {
        let result=thread::Builder::new().name("parallel-compiler-benchmark".into())
            .stack_size(32*1024*1024).spawn(move||{
                compare_compiler(Path::new(&args[1]),Path::new(&args[2]))
            }).unwrap().join().unwrap();
        if let Err(message)=result { eprintln!("{message}"); std::process::exit(1); }
        return;
    }
    let source_input=args.len()==4 && args[3]=="--source-input";
    let resources=args.len()==4 && args[3]=="--resources";
    let capabilities=resources || (args.len()==4 && args[3]=="--capabilities");
    assert!(args.len()==3 || capabilities || source_input, "trusted harness: module reference evidence [--capabilities|--resources|--source-input]");
    let result = thread::Builder::new().name("fixed-wasmtime-probe".into())
        .stack_size(32 * 1024 * 1024).spawn(move || {
            if source_input { qualify_source_input(Path::new(&args[0]),Path::new(&args[1]),Path::new(&args[2])) }
            else { run(Path::new(&args[0]), Path::new(&args[1]), Path::new(&args[2]), capabilities, resources) }
        }).unwrap().join().unwrap();
    if let Err(message) = result { eprintln!("{message}"); std::process::exit(1); }
}

fn compare_compiler(path:&Path,evidence_path:&Path)->Result<(),String>{
    let bytes=fs::read(path).map_err(string)?;
    if bytes.is_empty()||bytes.len()>80*1024*1024{return Err("Guest module size quota".into());}
    let mut samples=Vec::new();
    let expected=["forge_fixed_result_len","forge_fixed_result_ptr","forge_source_check",
                  "forge_source_prepare","forge_source_run","memory"];
    // ABBA order balances first-use and runner drift. Each sample has a new
    // Engine and Module, no serialization/cache and no guest execution.
    for parallel in [false,true,true,false] {
        let mut config=Config::new();
        config.consume_fuel(true).epoch_interruption(true).max_wasm_stack(STACK)
            .async_stack_size(32*1024*1024).wasm_multi_memory(false).wasm_memory64(false)
            .parallel_compilation(parallel);
        let engine=Engine::new(&config).map_err(string)?;
        let started=Instant::now();
        let module=Module::new(&engine,&bytes).map_err(string)?;
        let milliseconds=started.elapsed().as_millis();
        let mut exports=module.exports().map(|export|export.name().to_owned()).collect::<Vec<_>>();
        exports.sort();
        if module.imports().next().is_some()||exports.iter().map(String::as_str).ne(expected) {
            return Err("Unexpected zero-import source ABI in benchmark".into());
        }
        samples.push(json!({"parallel":parallel,"milliseconds":milliseconds}));
        println!("Compiler comparison parallel={parallel}: {milliseconds} ms");
        // Drop compiled machine code and engine before constructing the next.
        drop(module);
        drop(engine);
    }
    let report=json!({"result":"passed","scope":"trusted guest Module::new only, not CAD or release",
        "guest_bytes":bytes.len(),"available_parallelism":thread::available_parallelism().map(|n|n.get()).ok(),
        "samples":samples});
    fs::write(evidence_path,serde_json::to_vec_pretty(&report).map_err(string)?).map_err(string)
}

fn run(module_path: &Path, reference_path: &Path, evidence_path: &Path, capabilities:bool, resources:bool) -> Result<(),String> {
    let mut evidence = json!({"engine":"wasmtime 48.0.10","result":"failed",
        "limits":{"fuel":FUEL,"memory_bytes":MEMORY,"wasm_stack_bytes":STACK,
            "timeout_ms":TIMEOUT.as_millis(),"table_elements":10000,"instances":1},
        "cases":[],"canaries":[]});
    let result = qualify(module_path,reference_path,evidence_path,&mut evidence,capabilities,resources);
    match &result { Ok(()) => evidence["result"]=json!("passed"), Err(error) => evidence["error"]=json!(error) }
    fs::write(evidence_path,serde_json::to_vec_pretty(&evidence).unwrap()).map_err(string)?;
    result
}

fn qualify(module_path: &Path, reference_path: &Path, evidence_path: &Path, evidence: &mut Value, capabilities:bool, resources:bool) -> Result<(),String> {
    let mut config = Config::new();
    config.consume_fuel(true).epoch_interruption(true).max_wasm_stack(STACK)
        .async_stack_size(32 * 1024 * 1024)
        .wasm_multi_memory(false).wasm_memory64(false);
    let engine = Engine::new(&config).map_err(string)?;
    let references: Value = serde_json::from_slice(&fs::read(reference_path).map_err(string)?).map_err(string)?;
    let cases = references["cases"].as_array().ok_or("Missing fixture array")?;
    if cases.len()!=57 { return Err("Expected exact 57 fixtures".into()); }
    let extras:&[Value]=match (capabilities,references.get("capability_cases")) {
        (false,None)=>&[],
        (true,Some(Value::Array(rows))) if rows.len()==1 && rows[0]["name"]=="python_host_capabilities" && rows[0]["kind"]=="ast"=>rows,
        _=>return Err("Unexpected fixed capability fixture set".into()),
    };
    let resource_rows:&[Value]=match (resources,references.get("resource_cases")) {
        (false,None)=>&[],
        (true,Some(Value::Array(rows))) if rows.len()==4 && rows.iter().zip(RESOURCE_NAMES).all(|(row,name)|row["name"]==name && row["kind"]=="resource")=>rows,
        _=>return Err("Unexpected fixed resource fixture set".into()),
    };
    evidence["capability_mode"]=json!(capabilities);
    evidence["resource_mode"]=json!(resources);
    evidence["resource_cases"]=json!([]);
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
    if resources {
        let baseline=evidence["cases"][0]["result"].clone();
        for (offset,case) in resource_rows.iter().enumerate(){
            let name=case["name"].as_str().ok_or("Missing resource name")?;
            evidence["phase"]=json!("python-resource");
            evidence["current_fixture"]=json!(name);
            checkpoint(evidence_path,evidence)?;
            let mut row=resource_fixture(&engine,&module,(cases.len()+extras.len()+offset) as u32,name)?;
            // Negative instances are discarded, never resumed. Fresh model must still succeed.
            let mut fresh=store(&engine,FUEL,MEMORY)?;
            let (recovered,_)=watchdog(&engine,TIMEOUT,||fixture(&module,&mut fresh,0))?;
            if recovered!=baseline { return Err("Fresh-store recovery changed baseline IR".into()); }
            row["recovery"]=json!(true);
            evidence["resource_cases"].as_array_mut().unwrap().push(row);
            checkpoint(evidence_path,evidence)?;
            println!("Python resource verified: {name}");
        }
        evidence.as_object_mut().expect("evidence object").remove("current_fixture");
    }
    evidence["phase"]=json!("complete");
    Ok(())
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

const RESOURCE_NAMES:[&str;4]=["python_fuel","python_epoch","python_memory","python_recursion"];

fn resource_fixture(engine:&Engine,module:&Module,index:u32,name:&str)->Result<Value,String>{
    // Deliberately separate test budgets from ordinary model budgets.
    // Epoch-only probe uses the same approach as the existing WAT epoch canary.
    let (fuel,memory,timeout)=match name {
        "python_fuel"=>(FUEL,MEMORY,TIMEOUT),
        "python_epoch"=>(u64::MAX,MEMORY,Duration::from_secs(3)),
        "python_memory"=>(FUEL,96*1024*1024,TIMEOUT),
        "python_recursion"=>(FUEL,MEMORY,TIMEOUT),
        _=>return Err("Unknown resource probe".into()),
    };
    let mut state=store(engine,fuel,memory)?;
    let instance=Instance::new(&mut state,module,&[]).map_err(string)?;
    let call=instance.get_typed_func::<(u32,u32),u32>(&mut state,"forge_fixed_fixture").map_err(string)?;
    let pointer=instance.get_typed_func::<(),u32>(&mut state,"forge_fixed_result_ptr").map_err(string)?;
    let length=instance.get_typed_func::<(),u32>(&mut state,"forge_fixed_result_len").map_err(string)?;
    let mem=instance.get_memory(&mut state,"memory").ok_or("Missing memory")?;
    let initial=mem.data_size(&state);
    let mut seed=0;
    while seed==0 { let mut bytes=[0;4]; getrandom::fill(&mut bytes).map_err(string)?; seed=u32::from_le_bytes(bytes); }
    let started=Instant::now();
    let result=watchdog(engine,timeout,||call.call(&mut state,(index,seed)));
    let elapsed=started.elapsed();
    let remaining=state.get_fuel().map_err(string)?;
    let size=mem.data_size(&state);
    // Record the original typed trap before attempting marker inspection.
    eprintln!("{name}: status={:?}, fuel_used={}, memory_bytes={}, milliseconds={}",
        result.as_ref().map(|status|*status).map_err(|error|format!("{error:#}")),fuel-remaining,size,elapsed.as_millis());
    // Inspect only the two fixed, allocation-free result getters after a trap.
    // Do not call the resource fixture again or resume its Python VM.
    state.set_fuel(1_000_000).map_err(string)?;
    state.set_epoch_deadline(1);
    let observed=watchdog(engine,Duration::from_secs(1),||->Result<Value,String>{
        let len=length.call(&mut state,()).map_err(string)? as usize;
        let ptr=pointer.call(&mut state,()).map_err(string)? as usize;
        if len==0 {return Ok(Value::Null);}
        if len>1024 { return Err("Resource marker too large".into()); }
        let end=ptr.checked_add(len).filter(|end|*end<=size).ok_or("Resource marker out of bounds")?;
        serde_json::from_slice(mem.data(&state).get(ptr..end).ok_or("Missing marker")?).map_err(string)
    })?;
    let marker=observed==json!({"resource_ready":seed});
    let mut denied_growth=None;
    let outcome=match result {
        Ok(0) if name=="python_recursion" && observed==json!({"recursion":"denied"})=>"RecursionError",
        Ok(status)=>return Err(format!("{name}: unexpected guest status {status}, result {observed}")),
        Err(error)=>{
            if !marker { return Err(format!("{name}: trap before verified Python prelude (fuel_used={}, memory_bytes={size}, marker={observed}): {error:#}",fuel-remaining)); }
            let trap=error.downcast_ref::<Trap>();
            match name {
                "python_fuel" if trap==Some(&Trap::OutOfFuel)=>"OutOfFuel",
                "python_epoch" if trap==Some(&Trap::Interrupt)=>"Interrupt",
                "python_memory" if size>initial && size<=memory=>{
                    // Exact StoreLimits::memory_growing refusal, not generic OOM or a VM trap.
                    let message=format!("{error:#}");
                    let requested=message.split_once("forcing trap when growing memory to ")
                        .and_then(|(_,tail)|tail.split_whitespace().next())
                        .and_then(|value|value.parse::<usize>().ok())
                        .filter(|value|*value>memory)
                        .ok_or_else(||format!("{name}: not an explicit memory-limit denial: {error:#}"))?;
                    denied_growth=Some(requested);
                    "MemoryLimit"
                },
                "python_recursion" if trap==Some(&Trap::StackOverflow)=>"StackOverflow",
                _=>return Err(format!("{name}: unexpected resource trap: {error:#}")),
            }
        }
    };
    if size>memory {return Err("Memory cap exceeded".into());}
    Ok(json!({"name":name,"outcome":outcome,"prelude":marker || outcome=="RecursionError",
        "fuel_limit":fuel,"fuel_used":fuel-remaining,"timeout_ms":timeout.as_millis(),
        "milliseconds":elapsed.as_millis(),"initial_memory_bytes":initial,"memory_bytes":size,
        "memory_limit":memory,"denied_growth_bytes":denied_growth}))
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


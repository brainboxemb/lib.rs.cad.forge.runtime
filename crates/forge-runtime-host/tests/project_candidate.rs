//! Explicit branch-only qualification of independently rejected raw guest input.
#![cfg(feature="qualification")]
use forge_wasmtime_probe::project_source::{ProjectSource,MAX_PROJECT_WIRE_BYTES};
use serde_json::{Value,json};
use std::fs;
use wasmtime::{Caller,Config,Engine,Linker,Module,Store,StoreLimits,StoreLimitsBuilder};

struct State{limits:StoreLimits,calls:usize}

#[test]
#[ignore = "requires separately built project validation and execution guests"]
fn raw_project_guest_denials_and_cross_mode(){
    let mut config=Config::new();
    config.consume_fuel(true).wasm_multi_memory(false).wasm_memory64(false);
    let engine=Engine::new(&config).unwrap();
    let good=ProjectSource::new("model.py".into(),"pass".into(),vec![]).unwrap().encode();
    let mut trailing=good.clone();trailing.push(b' ');
    let duplicate=String::from_utf8(good.clone()).unwrap().replace("\"schema\":1","\"schema\":1,\"schema\":1").into_bytes();
    let manifest=|path:&str,source:&str,modules:Value|serde_json::to_vec(&json!({
        "schema":1,"entry":{"path":path,"source":source},"modules":modules})).unwrap();
    let invalid=[
        ("invalid-utf8",vec![0xff]),
        ("trailing",trailing),
        ("reordered",br#"{"schema":1,"entry":{"path":"model.py","source":"pass"},"modules":[]}"#.to_vec()),
        ("oversize-utf8",manifest("model.py",&("é".repeat(32768)+"x"),json!([]))),
        ("module-count",manifest("model.py","pass",Value::Array((0..65)
            .map(|i|json!({"kind":"namespace","name":format!("module{i}")})).collect()))),
        ("duplicate",duplicate),
        ("path-traversal",manifest("../model.py","pass",json!([]))),
        ("reserved-root",manifest("model.py","pass",json!([{"kind":"namespace","name":"forge"}]))),
        ("missing-parent",manifest("model.py","pass",json!([{"kind":"module","name":"absent.child","source":"pass"}]))),
        ("oversize-decoded",manifest("model.py",&"x".repeat(65537),json!([]))),
        ("unknown-field",serde_json::to_vec(&json!({"schema":1,"entry":{"path":"model.py","source":"pass"},"modules":[],"unknown":true})).unwrap()),
    ];
    for (variable,execution) in [("FORGE_PROJECT_VALIDATION_GUEST",false),("FORGE_PROJECT_EXECUTION_GUEST",true)]{
        let module=Module::new(&engine,fs::read(std::env::var(variable).expect("Project candidate guest path")).unwrap()).unwrap();
        let mut linker=Linker::<State>::new(&engine);
        let imports:Vec<_>=module.imports().map(|i|(i.module().to_owned(),i.name().to_owned())).collect();
        if execution{
            assert_eq!(imports,vec![("forge_stage".into(),"call".into())]);
            linker.func_wrap("forge_stage","call",|mut caller:Caller<'_,State>,_:u32,_:u32,_:u32,_:u32,_:u32,_:u32|->i32{
                caller.data_mut().calls+=1;-1
            }).unwrap();
        }else{assert!(imports.is_empty());}
        let make_store=||{
            let mut store=Store::new(&engine,State{limits:StoreLimitsBuilder::new().memory_size(256*1024*1024).build(),calls:0});
            store.limiter(|s|&mut s.limits);store.set_fuel(10_000_000_000).unwrap();store
        };
        let entries:&[&str]=if execution{&["forge_project_run"]}else{&["forge_project_run","forge_project_check"]};
        for entry in entries{
            for (name,raw) in &invalid{
                let mut store=make_store();
                let instance=linker.instantiate(&mut store,&module).unwrap();
                let prepare=instance.get_typed_func::<u32,u32>(&mut store,"forge_project_prepare").unwrap();
                let source_prepare=instance.get_typed_func::<u32,u32>(&mut store,"forge_source_prepare").unwrap();
                let run=instance.get_typed_func::<u32,u32>(&mut store,entry).unwrap();
                assert_eq!(prepare.call(&mut store,0).unwrap(),0);
                assert_eq!(prepare.call(&mut store,MAX_PROJECT_WIRE_BYTES as u32+1).unwrap(),0);
                let pointer=prepare.call(&mut store,raw.len() as u32).unwrap();
                assert_ne!(pointer,0);
                let memory=instance.get_memory(&mut store,"memory").unwrap();
                memory.write(&mut store,pointer as usize,raw).unwrap();
                assert_eq!(source_prepare.call(&mut store,1).unwrap(),0);
                assert_eq!(run.call(&mut store,1).unwrap(),2,"{variable}/{entry}/{name}");
                assert_eq!(run.call(&mut store,1).unwrap(),1);
                assert_eq!(prepare.call(&mut store,1).unwrap(),0);
                assert_eq!(store.data().calls,0);
                println!("Raw project denial verified: {variable} {entry} {name}");
            }
        }
        let mut store=make_store();
        let instance=linker.instantiate(&mut store,&module).unwrap();
        let p=instance.get_typed_func::<u32,u32>(&mut store,"forge_project_prepare").unwrap();
        let s=instance.get_typed_func::<u32,u32>(&mut store,"forge_source_run").unwrap();
        let run=instance.get_typed_func::<u32,u32>(&mut store,"forge_project_run").unwrap();
        let pointer=p.call(&mut store,good.len() as u32).unwrap();
        assert_ne!(pointer,0);
        instance.get_memory(&mut store,"memory").unwrap().write(&mut store,pointer as usize,&good).unwrap();
        assert_eq!(s.call(&mut store,1).unwrap(),2);
        assert_eq!(run.call(&mut store,1).unwrap(),1);
        assert_eq!(store.data().calls,0);
        let mut store=make_store();
        let instance=linker.instantiate(&mut store,&module).unwrap();
        let p=instance.get_typed_func::<u32,u32>(&mut store,"forge_project_prepare").unwrap();
        let s=instance.get_typed_func::<u32,u32>(&mut store,"forge_source_prepare").unwrap();
        assert_ne!(p.call(&mut store,MAX_PROJECT_WIRE_BYTES as u32).unwrap(),0);
        assert_eq!(s.call(&mut store,1).unwrap(),0);
        assert_eq!(store.data().calls,0);

        // Symmetric reservation: source input cannot be reused as project
        // input, and selecting a wrong run/check entry consumes the store.
        for entry in entries{
            let mut store=make_store();
            let instance=linker.instantiate(&mut store,&module).unwrap();
            let source_prepare=instance.get_typed_func::<u32,u32>(&mut store,"forge_source_prepare").unwrap();
            let source_run=instance.get_typed_func::<u32,u32>(&mut store,"forge_source_run").unwrap();
            let project_prepare=instance.get_typed_func::<u32,u32>(&mut store,"forge_project_prepare").unwrap();
            let project_entry=instance.get_typed_func::<u32,u32>(&mut store,entry).unwrap();
            let source=b"pass";
            let pointer=source_prepare.call(&mut store,source.len() as u32).unwrap();
            assert_ne!(pointer,0);
            instance.get_memory(&mut store,"memory").unwrap().write(&mut store,pointer as usize,source).unwrap();
            assert_eq!(project_prepare.call(&mut store,good.len() as u32).unwrap(),0);
            assert_eq!(project_entry.call(&mut store,1).unwrap(),2);
            assert_eq!(source_run.call(&mut store,1).unwrap(),1);
            assert_eq!(project_prepare.call(&mut store,1).unwrap(),0);
            assert_eq!(store.data().calls,0);
            println!("Reverse source/project one-use denial verified: {variable} {entry}");
        }
    }
}

//! Actual negotiated guest configuration negative and lifecycle checks.
#![cfg(feature="execution")]
use std::fs;
use wasmtime::{Caller,Config,Engine,Linker,Module,Store,StoreLimits,StoreLimitsBuilder};

struct State{limits:StoreLimits,calls:usize}
#[test]
fn actual_guest_configuration_bounds_and_one_use(){
    // This integration test requires a separately built trusted guest.
    // The documented host --lib unit-test command does not select it.
    // Qualification must fail, rather than silently pass, without the guest.
    let path=std::env::var("FORGE_TRANSPORT_GUEST")
        .expect("ABI 2 integration test requires FORGE_TRANSPORT_GUEST");
    let mut config=Config::new();config.consume_fuel(true).wasm_multi_memory(false).wasm_memory64(false);
    let engine=Engine::new(&config).unwrap();
    let module=Module::new(&engine,fs::read(path).unwrap()).unwrap();
    let imports:Vec<_>=module.imports().map(|i|(i.module().to_owned(),i.name().to_owned())).collect();
    assert_eq!(imports,vec![("forge_stage".into(),"call".into())]);
    let mut linker=Linker::<State>::new(&engine);
    linker.func_wrap("forge_stage","call",|mut caller:Caller<'_,State>,_:u32,_:u32,_:u32,_:u32,_:u32,_:u32|->i32{
        caller.data_mut().calls+=1;-1
    }).unwrap();
    let make=||{
        let mut store=Store::new(&engine,State{limits:StoreLimitsBuilder::new().memory_size(256*1024*1024).build(),calls:0});
        store.limiter(|s|&mut s.limits);store.set_fuel(10_000_000_000).unwrap();store
    };
    for cap in [65536,4194304]{
        let mut store=make();let instance=linker.instantiate(&mut store,&module).unwrap();
        let configure=instance.get_typed_func::<u32,u32>(&mut store,"forge_transport_configure").unwrap();
        for bad in [0,65535,4194305,u32::MAX]{assert_eq!(configure.call(&mut store,bad).unwrap(),2);}
        assert_eq!(configure.call(&mut store,cap).unwrap(),0);
        assert_eq!(configure.call(&mut store,cap).unwrap(),1);
        assert_eq!(configure.call(&mut store,if cap==65536{4194304}else{65536}).unwrap(),1);
        assert_eq!(store.data().calls,0);
    }
    let mut store=make();let instance=linker.instantiate(&mut store,&module).unwrap();
    let prepare=instance.get_typed_func::<u32,u32>(&mut store,"forge_source_prepare").unwrap();
    let run=instance.get_typed_func::<u32,u32>(&mut store,"forge_source_run").unwrap();
    let configure=instance.get_typed_func::<u32,u32>(&mut store,"forge_transport_configure").unwrap();
    let source=b"from _forge_host import call\ncall('future.unconfigured','{}')\n";
    let p=prepare.call(&mut store,source.len() as u32).unwrap();
    assert_ne!(p,0);
    instance.get_memory(&mut store,"memory").unwrap().write(&mut store,p as usize,source).unwrap();
    assert_eq!(run.call(&mut store,1).unwrap(),2);
    assert_eq!(configure.call(&mut store,65536).unwrap(),1);
    assert_eq!(run.call(&mut store,1).unwrap(),1);
    assert_eq!(prepare.call(&mut store,1).unwrap(),0);
    assert_eq!(store.data().calls,0);
    println!("Actual negotiated ABI configure bounds, unconfigured execution and one-use rejection passed");
}

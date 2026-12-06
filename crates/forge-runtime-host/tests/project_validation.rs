//! Actual zero-import project guest qualification.
#![cfg(feature="qualification")]
use forge_wasmtime_probe::{SourceValidator,project_source::{ProjectModule,ProjectSource,MAX_PROJECT_WIRE_BYTES}};
use serde_json::{Value,json};
use std::fs;
use wasmtime::{Caller,Config,Engine,Linker,Module,Store,StoreLimits,StoreLimitsBuilder};

struct State{limits:StoreLimits,calls:usize}

#[test]
#[ignore = "requires the separately built project validation guest"]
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
        ("reserved-root",manifest("model.py","pass",json!([{"kind":"namespace","name":"cbpf"}]))),
        ("missing-parent",manifest("model.py","pass",json!([{"kind":"module","name":"absent.child","source":"pass"}]))),
        ("oversize-decoded",manifest("model.py",&"x".repeat(65537),json!([]))),
        ("unknown-field",serde_json::to_vec(&json!({"schema":1,"entry":{"path":"model.py","source":"pass"},"modules":[],"unknown":true})).unwrap()),
    ];
    let mut guests=vec![("FORGE_PROJECT_VALIDATION_GUEST",false)];
    if std::env::var_os("FORGE_PROJECT_EXECUTION_GUEST").is_some(){
        guests.push(("FORGE_PROJECT_EXECUTION_GUEST",true));
    }
    for (variable,execution) in guests {
        let module=Module::new(&engine,fs::read(std::env::var(variable).expect("Project candidate guest path")).unwrap()).unwrap();
        let mut linker=Linker::<State>::new(&engine);
        if execution{
            let imports:Vec<_>=module.imports().map(|i|(i.module().to_owned(),i.name().to_owned())).collect();
            assert_eq!(imports,vec![("forge_stage".into(),"call".into())]);
            linker.func_wrap("forge_stage","call",|mut caller:Caller<'_,State>,_:u32,_:u32,_:u32,_:u32,_:u32,_:u32|->i32{
                caller.data_mut().calls+=1;-1
            }).unwrap();
        }else{assert!(module.imports().next().is_none());}
        let make_store=||{
            let mut store=Store::new(&engine,State{limits:StoreLimitsBuilder::new().memory_size(256*1024*1024).build(),calls:0});
            store.limiter(|s|&mut s.limits);store.set_fuel(10_000_000_000).unwrap();store
        };
        let entries:&[&str]=if execution{&["forge_project_run"]}else{&["forge_project_run","forge_project_check"]};
        let configured=|store:&mut Store<State>|{
            let instance=linker.instantiate(&mut *store,&module).unwrap();
            if execution{
                let configure=instance.get_typed_func::<u32,u32>(&mut *store,"forge_transport_configure").unwrap();
                assert_eq!(configure.call(&mut *store,65535).unwrap(),2);
                assert_eq!(configure.call(&mut *store,65536).unwrap(),0);
                assert_eq!(configure.call(&mut *store,65536).unwrap(),1);
            }
            instance
        };
        if execution{
            // A valid project with a callback must fail before any callback without negotiation.
            let unconfigured=ProjectSource::new("model.py".into(),
                "from _forge_host import call\ncall('test','{}')\n".into(),vec![]).unwrap().encode();
            let mut store=make_store();
            let instance=linker.instantiate(&mut store,&module).unwrap();
            let prepare=instance.get_typed_func::<u32,u32>(&mut store,"forge_project_prepare").unwrap();
            let run=instance.get_typed_func::<u32,u32>(&mut store,"forge_project_run").unwrap();
            let offset=prepare.call(&mut store,unconfigured.len() as u32).unwrap();
            assert_ne!(offset,0);
            instance.get_memory(&mut store,"memory").unwrap().write(&mut store,offset as usize,&unconfigured).unwrap();
            assert_eq!(run.call(&mut store,1).unwrap(),2);
            assert_eq!(run.call(&mut store,1).unwrap(),1);
            assert_eq!(store.data().calls,0);
        }
        for entry in entries{
            for (name,raw) in &invalid{
                let mut store=make_store();
                let instance=configured(&mut store);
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
        let instance=configured(&mut store);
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
        let instance=configured(&mut store);
        let p=instance.get_typed_func::<u32,u32>(&mut store,"forge_project_prepare").unwrap();
        let s=instance.get_typed_func::<u32,u32>(&mut store,"forge_source_prepare").unwrap();
        assert_ne!(p.call(&mut store,MAX_PROJECT_WIRE_BYTES as u32).unwrap(),0);
        assert_eq!(s.call(&mut store,1).unwrap(),0);
        assert_eq!(store.data().calls,0);

        // Symmetric reservation: source input cannot be reused as project
        // input, and selecting a wrong run/check entry consumes the store.
        for entry in entries{
            let mut store=make_store();
            let instance=configured(&mut store);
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

#[test]
#[ignore = "requires separately built ordinary and project validation guests"]
fn project_lifecycle_and_exact_catalog_ir() {
    let ordinary=fs::read(std::env::var("FORGE_SOURCE_VALIDATION_GUEST").unwrap()).unwrap();
    let project=fs::read(std::env::var("FORGE_PROJECT_VALIDATION_GUEST").unwrap()).unwrap();
    let mut v1=SourceValidator::from_trusted_wasm(&ordinary).unwrap();
    let mut v2=SourceValidator::from_trusted_wasm(&project).unwrap();
    let module=|name:&str,source:&str|ProjectModule::Module{name:name.into(),source:source.into()};
    let ns=|name:&str|ProjectModule::Namespace{name:name.into()};
    let make=|entry:&str,modules|ProjectSource::new("model.py".into(),entry.into(),modules).unwrap();
    let box_source="from cbpf import Box\nmodel = Box(1,2,3)\n";
    let baseline=v1.evaluate_ir(box_source).unwrap().result;
    assert_eq!(baseline["ok"],true);
    assert!(!v1.supports_project_source());
    assert!(v2.supports_project_source());
    assert_eq!(v2.evaluate_ir(box_source).unwrap().result["ir"],baseline["ir"]);
    let good=make("import HubPanel\nimport HubPanel as again\nassert again is HubPanel\nmodel = HubPanel.make()\n",
        vec![module("HubPanel","from cbpf import Box\nfrom Dimensions import size\ndef make(): return Box(*size())\n"),
            module("Dimensions","def size(): return (1,2,3)\n")]);
    assert!(v1.evaluate_project_ir(&good).is_err());
    let syntax=v2.check_project_syntax(&good).unwrap().result;
    assert_eq!(syntax["ok"],true);
    assert_eq!(syntax["files_checked"],3);
    assert_eq!(v2.evaluate_project_ir(&good).unwrap().result["ir"],baseline["ir"]);
    let changed=make("import HubPanel\nmodel = HubPanel.make()\n",
        vec![module("HubPanel","from cbpf import Box\ndef make(): return Box(4,2,3)\n")]);
    let changed_ir=v2.evaluate_ir("from cbpf import Box\nmodel = Box(4,2,3)\n").unwrap().result["ir"].clone();
    assert_ne!(changed_ir,baseline["ir"]);
    assert_eq!(v2.evaluate_project_ir(&changed).unwrap().result["ir"],changed_ir);
    let missing=make("import HubPanel\nmodel = HubPanel.make()\n",vec![]);
    let denied=v2.evaluate_project_ir(&missing).unwrap().result;
    assert_eq!(denied["ok"],false);
    assert!(denied.to_string().contains("HubPanel"));
    assert_eq!(v2.evaluate_project_ir(&good).unwrap().result["ir"],baseline["ir"]);
    let explicit=make("from models.pkg import make\nmodel = make()\n",vec![
        ns("models"),ProjectModule::Package{name:"models.pkg".into(),source:"from .helper import make\n".into()},
        module("models.pkg.helper","from cbpf import Box\ndef make(): return Box(1,2,3)\n")]);
    assert_eq!(v2.evaluate_project_ir(&explicit).unwrap().result["ir"],baseline["ir"]);
    let cycle=make("from models import a\nassert a.b.a is a\nmodel = a.make()\n",vec![
        ns("models"),module("models.a","from . import b\nfrom cbpf import Box\ndef make(): return Box(b.width(),2,3)\n"),
        module("models.b","from . import a\ndef width(): return 1\n")]);
    assert_eq!(v2.evaluate_project_ir(&cycle).unwrap().result["ir"],baseline["ir"]);
    let syntax_only=make("raise RuntimeError('must not execute')\n",vec![module("Helper","raise RuntimeError('must not execute')\n")]);
    assert_eq!(v2.check_project_syntax(&syntax_only).unwrap().result["ok"],true);
    let invalid=make("def entry_bad(\n",vec![module("Z","def z_bad(\n"),module("A","def a_bad(\n")]);
    let result=v2.check_project_syntax(&invalid).unwrap().result;
    assert_eq!(result["ok"],false);
    let diagnostics=result["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(),3);
    for (row,path) in diagnostics.iter().zip(["model.py","A.py","Z.py"]) {
        assert_eq!(row["location"]["path"],format!("document://project/{path}"));
        assert_eq!(row["location"]["line"],1);
    }
    let runtime_error=make("import Helper\nmodel = Helper.make()\n",vec![module("Helper","def make(): raise RuntimeError('HELPER_DIAGNOSTIC_MARKER')\n")]);
    let result=v2.evaluate_project_ir(&runtime_error).unwrap().result;
    assert_eq!(result["ok"],false);
    assert!(result.to_string().contains("HELPER_DIAGNOSTIC_MARKER"));
    // Runtime helper location remains a separately tracked upstream diagnostic.
    println!("Helper runtime diagnostic: {result}");
    let fixture:Value=serde_json::from_slice(&fs::read(std::env::var("FORGE_PROJECT_CATALOG_INPUT").unwrap()).unwrap()).unwrap();
    let cases=fixture["cases"].as_array().unwrap();
    assert_eq!(cases.iter().map(|case|case["name"].as_str().unwrap()).collect::<Vec<_>>(),
        ["hub75-basic","wood-leddisplay-v1","wood-leddisplay-v2"]);
    for (case,source_bytes) in cases.iter().zip([8242,23941,28059]) {
        let name=case["name"].as_str().unwrap();
        let modules=case["modules"].as_array().unwrap();
        let catalog=ProjectSource::new(case["entry_path"].as_str().unwrap().into(),case["entry"].as_str().unwrap().into(),
            modules.iter().map(|m|module(m["name"].as_str().unwrap(),m["source"].as_str().unwrap())).collect()).unwrap();
        assert_eq!(catalog.source_bytes(),source_bytes,"{name}");
        #[cfg(feature="project-preprocessor")]
        let catalog=prepare_exact_catalog(case,&catalog);
        let syntax=v2.check_project_syntax(&catalog).unwrap().result;
        assert_eq!(syntax["ok"],true,"{name}: {syntax}");
        assert_eq!(syntax["files_checked"],modules.len()+1,"{name}");
        let actual=v2.evaluate_project_ir(&catalog).unwrap();
        assert_eq!(actual.result["ok"],true,"{name}: {}",actual.result);
        assert_eq!(actual.result["ir"],case["expected_ir"],"{name}: actual catalog IR differs from exact CPython source");
        println!("Exact catalog {name} IR: {} source bytes, {} wire bytes, {} fuel, {} ms",catalog.source_bytes(),catalog.encode().len(),actual.fuel_used,actual.milliseconds);
    }
}

#[cfg(feature="project-preprocessor")]
fn prepare_exact_catalog(case:&Value,expected:&ProjectSource)->ProjectSource{
    use forge_wasmtime_probe::project_preprocessor::{prepare,ProjectInput};
    use std::{collections::BTreeMap,path::{Path,PathBuf}};
    struct Cleanup(PathBuf);
    impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let name=case["name"].as_str().unwrap();
    let dir=std::env::temp_dir().join(format!("forge-catalog-preprocessor-{}-{name}",std::process::id()));
    fs::create_dir(&dir).unwrap();
    let root=Cleanup(dir.canonicalize().unwrap());
    let rows=case["files"].as_array().unwrap();
    let entry=Path::new(rows[0]["path"].as_str().unwrap());
    for (index,row) in rows.iter().enumerate(){
        let path=root.0.join(row["path"].as_str().unwrap());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let source=if index==0{expected.entry_source()}else{
            let module=path.file_stem().unwrap().to_str().unwrap();
            expected.modules().iter().find(|m|m.name()==module).unwrap().source().unwrap()
        };
        fs::write(&path,source.as_bytes()).unwrap();
        assert_eq!(fs::metadata(path).unwrap().len(),row["bytes"].as_u64().unwrap());
    }
    let base=root.0.join(entry.parent().unwrap());
    let prepared=prepare(ProjectInput{workspace_root:&root.0,project_dir:&base,entry:Path::new(entry.file_name().unwrap()),
        entry_source:expected.entry_source(),import_paths:&["../../../**/cbpf".into()],buffers:&BTreeMap::new()}).unwrap();
    assert_eq!(prepared.files.len(),rows.len());
    assert_eq!(prepared.source, *expected,"{name}: discovered source closure differs from the independent expected fixture");
    println!("Actual preprocessor closure: {name}, {} files, {} bytes",prepared.files.len(),prepared.source.source_bytes());
    prepared.source
}

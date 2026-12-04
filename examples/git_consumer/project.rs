//! Independent consumer of the branch-only project validation ABI.
use forge_wasmtime_probe::{SourceValidator,Value};
use forge_wasmtime_probe::project_source::{ProjectModule,ProjectSource};
use std::{fs,path::PathBuf};

pub fn qualify(v1:&mut SourceValidator,baseline:&Value,manifest_path:PathBuf,output:PathBuf)->Result<(),String>{
    let manifest:Value=fs::read_to_string(&manifest_path).map_err(string)?.parse().map_err(string)?;
    let module=manifest_path.parent().ok_or("Missing manifest directory")?.join(field(&manifest,"guest")?);
    let mut validator=SourceValidator::from_trusted_wasm(&fs::read(module).map_err(string)?)?;
    let make=|entry:&str,modules|ProjectSource::new("model.py".into(),entry.into(),modules).map_err(string);
    let ns=|name:&str|ProjectModule::Namespace{name:name.into()};
    let module=|name:&str,source:&str|ProjectModule::Module{name:name.into(),source:source.into()};
    let good=make("from models import helper\nfrom models import helper as again\nassert helper is again\nassert helper.__file__ == 'document://project/models/helper.py'\nassert helper.__package__ == 'models'\nmodel = helper.make()\n",
        vec![ns("models"),module("models.dimensions","def dimensions():\n    return (1,2,3)\n"),
            module("models.helper","from .dimensions import dimensions\nfrom forge import Box\ndef make():\n    return Box(*dimensions())\n")])?;
    if v1.supports_project_source()||v1.evaluate_project_ir(&good).is_ok()||!validator.supports_project_source(){
        return Err("Project ABI inventory distinction failed".into());
    }
    let mut rows=vec![row("v1-rejects-project",object([("ok",Value::Bool(true))]))];
    let single=validator.evaluate_ir("from forge import Box\nmodel = Box(1,2,3)\n").map_err(string)?.result;
    parity(&single,baseline)?; rows.push(row("v2-single-source",single));
    let project=validator.evaluate_project_ir(&good).map_err(string)?.result;
    parity(&project,baseline)?; rows.push(row("project-ir",project));
    let explicit=make("from models.pkg import make\nmodel = make()\n",vec![
        ns("models"),ProjectModule::Package{name:"models.pkg".into(),source:"from .helper import make\n".into()},
        module("models.pkg.helper","from forge import Box\ndef make():\n    return Box(1,2,3)\n")])?;
    let result=validator.evaluate_project_ir(&explicit).map_err(string)?.result;
    parity(&result,baseline)?;rows.push(row("explicit-package",result));
    let syntax=make("raise RuntimeError('entry must not execute')\n",vec![
        ns("models"),module("models.helper","raise RuntimeError('helper must not execute')\n")])?;
    let result=validator.check_project_syntax(&syntax).map_err(string)?.result;
    if result["ok"]!=true||result["files_checked"]!=2||result["diagnostics"].as_array().is_none_or(|a|!a.is_empty()){
        return Err(format!("Project syntax executed source or missed files: {result}"));
    }
    rows.push(row("syntax-no-execution",result));
    let invalid=make("pass\n",vec![ns("models"),module("models.helper","def bad(\n")])?;
    let result=validator.check_project_syntax(&invalid).map_err(string)?.result;
    if result["ok"]!=false||result["diagnostics"][0]["location"]["path"]!="document://project/models/helper.py"
        ||result["diagnostics"][0]["location"]["line"]!=1{
        return Err(format!("Wrong helper syntax diagnostic: {result}"));
    }
    rows.push(row("helper-syntax-location",result));
    let missing=make("from models import helper\nmodel = helper.make()\n",vec![ns("models")])?;
    let result=validator.evaluate_project_ir(&missing).map_err(string)?.result;
    if result["ok"]!=false||!result.to_string().contains("helper"){
        return Err(format!("Unprovided helper unexpectedly imported: {result}"));
    }
    rows.push(row("missing-module",result));
    let broken=make("from models import helper\nmodel = helper.make()\n",vec![ns("models"),
        module("models.helper","def make():\n    raise RuntimeError('HELPER_DIAGNOSTIC_MARKER')\n")])?;
    let result=validator.evaluate_project_ir(&broken).map_err(string)?.result;
    if result["ok"]!=false||!result.to_string().contains("HELPER_DIAGNOSTIC_MARKER"){
        return Err(format!("Helper runtime error lost: {result}"));
    }
    rows.push(row("helper-runtime-diagnostic",result));
    let result=validator.evaluate_ir("from models import helper\nmodel = helper.make()\n").map_err(string)?.result;
    if result["ok"]!=false||!result.to_string().contains("models"){
        return Err(format!("Project module leaked across fresh store: {result}"));
    }
    rows.push(row("fresh-store",result));
    let result=validator.evaluate_project_ir(&good).map_err(string)?.result;
    parity(&result,baseline)?;rows.push(row("recovery",result));
    let cycle=make("from models import a\nassert a.b.a is a\nmodel = a.make()\n",vec![
        ns("models"),module("models.a","from . import b\nfrom forge import Box\ndef make():\n    return Box(b.width(),2,3)\n"),
        module("models.b","from . import a\ndef width():\n    return 1\n")])?;
    let result=validator.evaluate_project_ir(&cycle).map_err(string)?.result;
    parity(&result,baseline)?;rows.push(row("circular-import",result));
    let changed_baseline=validator.evaluate_ir("from forge import Box\nmodel = Box(4,2,3)\n").map_err(string)?.result;
    if changed_baseline["ok"]!=true||changed_baseline["ir"]==*baseline{
        return Err("Invalid independent changed-helper baseline".into());
    }
    let changed=make("from models import helper\nmodel = helper.make()\n",vec![
        ns("models"),module("models.helper","from forge import Box\ndef make():\n    return Box(4,2,3)\n")])?;
    let result=validator.evaluate_project_ir(&changed).map_err(string)?.result;
    parity(&result,&changed_baseline["ir"])?;rows.push(row("fresh-helper-content",result));
    let invalid=make("def entry_bad(\n",vec![
        ns("models"),module("models.z","def z_bad(\n"),module("models.a","def a_bad(\n")])?;
    let result=validator.check_project_syntax(&invalid).map_err(string)?.result;
    let expected=["document://project/model.py","document://project/models/a.py","document://project/models/z.py"];
    let diagnostics=result["diagnostics"].as_array().ok_or("Missing syntax diagnostics")?;
    if result["ok"]!=false||result["files_checked"]!=3||diagnostics.len()!=3
        ||diagnostics.iter().zip(expected).any(|(d,path)|d["location"]["path"]!=path||d["location"]["line"]!=1){
        return Err(format!("Incomplete or unordered project syntax diagnostics: {result}"));
    }
    rows.push(row("multiple-syntax-errors",result));
    let report=object([
        ("scope",Value::from("branch-only project validation; no CAD")),
        ("guest_sha256",manifest["guest_sha256"].clone()),("runtime_revision",manifest["runtime_revision"].clone()),
        ("forge_revision",manifest["forge_revision"].clone()),("cases",Value::Array(rows)),
    ]);
    fs::write(&output,report.to_string()).map_err(string)?;
    qualify_catalog(&mut validator,&manifest,output.parent().ok_or("Missing report directory")?)?;
    Ok(())
}
fn parity(value:&Value,baseline:&Value)->Result<(),String>{
    if value["ok"]!=true||value["ir"]!=*baseline{Err(format!("Project IR differs: {value}"))}else{Ok(())}
}
fn row(name:&str,result:Value)->Value{
    println!("Project candidate {name}: {result}");
    object([("name",Value::from(name)),("result",result)])
}
fn object<const N:usize>(entries:[(&str,Value);N])->Value{
    Value::Object(entries.into_iter().map(|(key,value)|(key.to_owned(),value)).collect())
}
fn field<'a>(value:&'a Value,key:&str)->Result<&'a str,String>{value[key].as_str().ok_or_else(||format!("Missing {key}"))}
fn string(e:impl std::fmt::Display)->String{e.to_string()}

fn qualify_catalog(validator:&mut SourceValidator,manifest:&Value,dir:&std::path::Path)->Result<(),String>{
    // Generic exact decimal-to-binary64 check for the observed one-ULP case.
    let decimal="-14.981562499999999";
    let parsed=decimal.parse::<Value>().map_err(string)?;
    let expected=decimal.parse::<f64>().map_err(string)?;
    println!("Exact JSON float parse: literal={decimal}, parsed={parsed}, bits={:016x}, expected={:016x}",
        parsed.as_f64().ok_or("Missing numeric value")?.to_bits(),expected.to_bits());
    if parsed.as_f64().unwrap().to_bits()!=expected.to_bits(){
        return Err("JSON parser lost binary64 precision".into());
    }
    let data:Value=fs::read_to_string(dir.join("project-catalog-input.json")).map_err(string)?.parse().map_err(string)?;
    let mut rows=Vec::new();
    for fixture in data["cases"].as_array().ok_or("Missing actual catalog cases")?{
        let name=field(fixture,"name")?;
        let mut modules=Vec::new();
        for row in fixture["modules"].as_array().ok_or("Missing project modules")?{
            let module=field(row,"name")?.to_owned();
            modules.push(match field(row,"kind")?{
                "namespace"=>ProjectModule::Namespace{name:module},
                "module"=>ProjectModule::Module{name:module,source:field(row,"source")?.to_owned()},
                _=>return Err("Unexpected catalog module kind".into()),
            });
        }
        let project=ProjectSource::new(field(fixture,"entry_path")?.to_owned(),field(fixture,"entry_source")?.to_owned(),modules).map_err(string)?;
        let syntax=validator.check_project_syntax(&project).map_err(string)?;
        if syntax.result["ok"]!=true||syntax.result["files_checked"]!=2{
            return Err(format!("{name}: actual catalog syntax failed: {}",syntax.result));
        }
        let result=validator.evaluate_project_ir(&project).map_err(string)?;
        if result.result["ok"]!=true{
            return Err(format!("{name}: actual catalog validation failed: {}",result.result));
        }
        println!("Actual modular catalog {name}: source={}, wire={}, result={}, fuel={}, ms={}",
            project.source_bytes(),project.encode().len(),result.result.to_string().len(),result.fuel_used,result.milliseconds);
        rows.push(object([
            ("name",Value::from(name)),("source_bytes",Value::from(project.source_bytes())),
            ("wire_bytes",Value::from(project.encode().len())),("syntax",syntax.result),
            ("fuel_used",Value::from(result.fuel_used)),("milliseconds",Value::from(result.milliseconds as u64)),
            ("result",result.result),
        ]));
    }
    let report=object([
        ("scope",Value::from("actual modular catalog source IR; no CAD")),
        ("catalog",data["catalog"].clone()),("guest_sha256",manifest["guest_sha256"].clone()),
        ("runtime_revision",manifest["runtime_revision"].clone()),("forge_revision",manifest["forge_revision"].clone()),
        ("cases",Value::Array(rows)),
    ]);
    fs::write(dir.join("project-catalog-parity.json"),report.to_string()).map_err(string)?;
    Ok(())
}

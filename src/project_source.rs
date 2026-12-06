//! Shared bounded project manifest. No filesystem, interpreter, CAD or host transport.
use serde_json::{Value,json};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_PROJECT_SOURCE_BYTES:usize=65536;
pub const MAX_PROJECT_WIRE_BYTES:usize=512*1024;
pub const MAX_PROJECT_MODULES:usize=64;
const INVENTORY:&str=include_str!("../runtime/sources.json");

#[derive(Clone,Debug,PartialEq,Eq)]
pub enum ProjectModule{
    Module{name:String,source:String},
    Package{name:String,source:String},
    Namespace{name:String},
}
impl ProjectModule{
    pub fn name(&self)->&str{match self{Self::Module{name,..}|Self::Package{name,..}|Self::Namespace{name}=>name}}
    pub fn source(&self)->Option<&str>{match self{Self::Module{source,..}|Self::Package{source,..}=>Some(source),Self::Namespace{..}=>None}}
    pub fn path(&self)->Option<String>{
        match self{
            Self::Module{name,..}=>Some(format!("{}.py",name.replace('.',"/"))),
            Self::Package{name,..}=>Some(format!("{}/__init__.py",name.replace('.',"/"))),
            Self::Namespace{..}=>None,
        }
    }
    fn is_package(&self)->bool{!matches!(self,Self::Module{..})}
    fn to_value(&self)->Value{
        match self{
            Self::Module{name,source}=>json!({"kind":"module","name":name,"source":source}),
            Self::Package{name,source}=>json!({"kind":"package","name":name,"source":source}),
            Self::Namespace{name}=>json!({"kind":"namespace","name":name}),
        }
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ProjectError(pub &'static str);
impl std::fmt::Display for ProjectError{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(self.0)}
}
impl std::error::Error for ProjectError{}

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct ProjectSource{
    entry_path:String,entry_source:String,modules:Vec<ProjectModule>,
}
impl ProjectSource{
    pub fn new(entry_path:String,entry_source:String,mut modules:Vec<ProjectModule>)->Result<Self,ProjectError>{
        if !valid_path(&entry_path)||entry_source.is_empty(){return Err(ProjectError("Invalid project entry"));}
        if modules.len()>MAX_PROJECT_MODULES{return Err(ProjectError("Project module count exceeded"));}
        let reserved=reserved_roots()?;
        let mut names=BTreeSet::new();
        let mut packages=BTreeMap::new();
        let mut paths=BTreeSet::from([entry_path.to_ascii_lowercase()]);
        let mut bytes=entry_source.len();
        for module in &modules{
            let name=module.name();
            if !valid_name(name){return Err(ProjectError("Invalid project module name"));}
            let root=name.split('.').next().unwrap();
            if reserved.contains(&root.to_ascii_lowercase()){return Err(ProjectError("Reserved project module root"));}
            if !names.insert(name.to_ascii_lowercase()){return Err(ProjectError("Duplicate project module name"));}
            packages.insert(name,module.is_package());
            if let Some(path)=module.path(){
                if !valid_path(&path)||!paths.insert(path.to_ascii_lowercase()){return Err(ProjectError("Duplicate or invalid project file"));}
            }
            bytes=bytes.checked_add(module.source().map_or(0,str::len)).ok_or(ProjectError("Project source size exceeded"))?;
        }
        if bytes>MAX_PROJECT_SOURCE_BYTES{return Err(ProjectError("Project source size exceeded"));}
        for name in packages.keys(){
            if let Some((parent,_))=name.rsplit_once('.'){
                if packages.get(parent)!=Some(&true){return Err(ProjectError("Missing or non-package project parent"));}
            }
        }
        drop(packages);
        modules.sort_by(|a,b|a.name().cmp(b.name()));
        let project=Self{entry_path,entry_source,modules};
        if project.encode().len()>MAX_PROJECT_WIRE_BYTES{return Err(ProjectError("Project wire size exceeded"));}
        Ok(project)
    }
    pub fn entry_path(&self)->&str{&self.entry_path}
    pub fn entry_source(&self)->&str{&self.entry_source}
    pub fn modules(&self)->&[ProjectModule]{&self.modules}
    pub fn source_bytes(&self)->usize{
        self.entry_source.len()+self.modules.iter().filter_map(ProjectModule::source).map(str::len).sum::<usize>()
    }
    /// Canonical encoding only, sorted module names; no arbitrary JSON supplied by a caller.
    pub fn encode(&self)->Vec<u8>{
        let mut value=json!({"schema":1,"entry":{"path":self.entry_path,"source":self.entry_source},
            "modules":self.modules.iter().map(ProjectModule::to_value).collect::<Vec<_>>()});
        // Cargo consumers can enable serde_json/preserve_order independently
        // of the frozen guest. Canonical project identity must not depend on it.
        value.sort_all_objects();
        serde_json::to_vec(&value).expect("string-only project JSON")
    }
    /// Independently validate canonical bounded guest input. Exact byte equality
    /// after typed reconstruction rejects duplicate keys, aliases and trailing data.
    pub fn decode(raw:&[u8])->Result<Self,ProjectError>{
        if raw.is_empty()||raw.len()>MAX_PROJECT_WIRE_BYTES{return Err(ProjectError("Project wire size exceeded"));}
        let value:Value=serde_json::from_slice(raw).map_err(|_|ProjectError("Invalid project JSON"))?;
        if !exact_fields(&value,&["schema","entry","modules"])||value["schema"]!=1{
            return Err(ProjectError("Invalid project schema"));
        }
        let entry=&value["entry"];
        if !exact_fields(entry,&["path","source"]){return Err(ProjectError("Invalid project entry schema"));}
        let rows=value["modules"].as_array().ok_or(ProjectError("Invalid project modules"))?;
        if rows.len()>MAX_PROJECT_MODULES{return Err(ProjectError("Project module count exceeded"));}
        let mut modules=Vec::with_capacity(rows.len());
        for row in rows{
            let name=field(row,"name")?.to_owned();
            let module=match field(row,"kind")?{
                "module" if exact_fields(row,&["kind","name","source"])=>ProjectModule::Module{name,source:field(row,"source")?.to_owned()},
                "package" if exact_fields(row,&["kind","name","source"])=>ProjectModule::Package{name,source:field(row,"source")?.to_owned()},
                "namespace" if exact_fields(row,&["kind","name"])=>ProjectModule::Namespace{name},
                _=>return Err(ProjectError("Invalid project module schema")),
            };
            modules.push(module);
        }
        let project=Self::new(field(entry,"path")?.to_owned(),field(entry,"source")?.to_owned(),modules)?;
        if project.encode()!=raw{return Err(ProjectError("Noncanonical project input"));}
        Ok(project)
    }
}

fn field<'a>(value:&'a Value,key:&str)->Result<&'a str,ProjectError>{
    value[key].as_str().ok_or(ProjectError("Invalid project string"))
}
fn exact_fields(value:&Value,keys:&[&str])->bool{
    value.as_object().is_some_and(|map|map.len()==keys.len()&&keys.iter().all(|key|map.contains_key(*key)))
}
pub(crate) fn valid_name(name:&str)->bool{
    !name.is_empty()&&name.len()<=256&&name.split('.').all(|segment|{
        let mut bytes=segment.bytes();
        bytes.next().is_some_and(|b|b.is_ascii_alphabetic()||b==b'_')&&bytes.all(|b|b.is_ascii_alphanumeric()||b==b'_')
    })
}
fn valid_path(path:&str)->bool{
    !path.is_empty()&&path.len()<=1024&&path.ends_with(".py")&&path.split('/').all(|part|
        !part.is_empty()&&part!="."&&part!=".."&&part.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.')))
}
pub(crate) fn reserved_roots()->Result<BTreeSet<String>,ProjectError>{
    let inventory:Value=serde_json::from_str(INVENTORY).map_err(|_|ProjectError("Invalid frozen inventory"))?;
    let mut roots=BTreeSet::new();
    for group in ["stdlib","forge"]{
        for row in inventory[group]["files"].as_array().ok_or(ProjectError("Invalid frozen inventory"))?{
            let target=field(row,"target")?;
            let first=target.split('/').next().unwrap_or("");
            roots.insert(first.strip_suffix(".py").unwrap_or(first).to_ascii_lowercase());
        }
    }
    for name in ["sys","builtins","_imp","_frozen_importlib","_frozen_importlib_external","_forge_runtime","_forge_host",
        "posix","nt","os","io","_io","marshal","math","time","_thread","socket","_socket","ctypes","subprocess"]{
        roots.insert(name.into());
    }
    Ok(roots)
}

#[cfg(test)]
mod tests{
    use super::*;
    fn ns(name:&str)->ProjectModule{ProjectModule::Namespace{name:name.into()}}
    fn module(name:&str,source:&str)->ProjectModule{ProjectModule::Module{name:name.into(),source:source.into()}}
    fn project(modules:Vec<ProjectModule>)->Result<ProjectSource,ProjectError>{
        ProjectSource::new("model.py".into(),"pass".into(),modules)
    }
    #[test]
    fn canonical_order_and_exact_wire(){
        let a=project(vec![ns("models"),module("models.helper","x=1")]).unwrap();
        let b=project(vec![module("models.helper","x=1"),ns("models")]).unwrap();
        assert_eq!(a.encode(),b.encode());
        let expected=br#"{"entry":{"path":"model.py","source":"pass"},"modules":[{"kind":"namespace","name":"models"},{"kind":"module","name":"models.helper","source":"x=1"}],"schema":1}"#;
        assert_eq!(a.encode().as_slice(),expected);
        let reordered=br#"{"schema":1,"entry":{"path":"model.py","source":"pass"},"modules":[{"kind":"namespace","name":"models"},{"kind":"module","name":"models.helper","source":"x=1"}]}"#;
        assert!(ProjectSource::decode(reordered).is_err());
        assert_eq!(ProjectSource::decode(&a.encode()).unwrap(),a);
        let mut trailing=a.encode();trailing.push(b' ');
        assert!(ProjectSource::decode(&trailing).is_err());
        let duplicate=String::from_utf8(a.encode()).unwrap().replace("\"schema\":1","\"schema\":1,\"schema\":1");
        assert!(ProjectSource::decode(duplicate.as_bytes()).is_err());
    }
    #[test]
    fn exact_decoded_utf8_and_module_count_boundaries(){
        let text="é".repeat(MAX_PROJECT_SOURCE_BYTES/2);
        let exact=ProjectSource::new("model.py".into(),text.clone(),vec![]).unwrap();
        assert_eq!(exact.source_bytes(),MAX_PROJECT_SOURCE_BYTES);
        assert_eq!(ProjectSource::decode(&exact.encode()).unwrap(),exact);
        assert!(ProjectSource::new("model.py".into(),text+"x",vec![]).is_err());

        let modules:Vec<_>=(0..MAX_PROJECT_MODULES).map(|i|ns(&format!("module{i}"))).collect();
        let exact=project(modules.clone()).unwrap();
        assert_eq!(exact.modules().len(),MAX_PROJECT_MODULES);
        assert_eq!(ProjectSource::decode(&exact.encode()).unwrap(),exact);
        let mut too_many=modules;
        too_many.push(ns("extra"));
        assert!(project(too_many).is_err());

        // Decoded aggregate bound counts entry and helper bytes, not characters,
        // escaped JSON size or metadata-only namespace records.
        let helper="é".repeat((MAX_PROJECT_SOURCE_BYTES-4)/2);
        let exact=ProjectSource::new("model.py".into(),"pass".into(),
            vec![ns("models"),module("models.helper",&helper)]).unwrap();
        assert_eq!(exact.source_bytes(),MAX_PROJECT_SOURCE_BYTES);
        assert_eq!(ProjectSource::decode(&exact.encode()).unwrap(),exact);
        assert!(ProjectSource::new("model.py".into(),"pass".into(),
            vec![ns("models"),module("models.helper",&(helper+"x"))]).is_err());
    }

    #[test]
    fn s110_flat_module_names_and_reserved_namespace(){
        let project=ProjectSource::new("model.py".into(),"import HubPanel\n".into(),
            vec![module("HubPanel","from cbpf import Box\n")]).unwrap();
        assert_eq!(ProjectSource::decode(&project.encode()).unwrap(),project);
        assert!(ProjectSource::new("model.py".into(),"pass".into(),
            vec![module("cbpf","pass")]).is_err());
    }
    #[test]
    fn project_manifest_denials(){
        for modules in [
            vec![module("cbpf","pass")],vec![ns("sys")],vec![ns("_forge_runtime")],vec![ns("importlib")],
            vec![ns("posix")],vec![module("missing.child","pass")],vec![module("parent","pass"),module("parent.child","pass")],
            vec![ns("models"),ns("Models")],vec![ns("../outside")],vec![module("model","pass")],
        ]{assert!(project(modules).is_err());}
        for path in ["../model.py","/model.py","a//model.py","a/../model.py","C:/model.py","a\\model.py"]{
            assert!(ProjectSource::new(path.into(),"pass".into(),vec![]).is_err(),"{path}");
        }
        assert!(project((0..65).map(|i|ns(&format!("module{i}"))).collect()).is_err());
        assert!(ProjectSource::new("model.py".into(),"x".repeat(65536),vec![module("helper","x")]).is_err());
        assert!(ProjectSource::new("model.py".into(),"x".repeat(65536),vec![]).is_ok());
    }
}

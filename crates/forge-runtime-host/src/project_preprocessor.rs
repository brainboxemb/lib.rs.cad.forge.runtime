//! Shared local source preparation for the S110 flat-module import contract.
//! No Python execution, guest filesystem grant, GUI policy or CAD command handling.
use crate::project_source::{ProjectModule,ProjectSource,MAX_PROJECT_MODULES,MAX_PROJECT_SOURCE_BYTES,valid_name,reserved_roots};
use glob::{MatchOptions,Pattern};
use ruff_python_ast::{Expr,Stmt,visitor::{Visitor,walk_expr,walk_stmt}};
use std::{collections::{BTreeMap,BTreeSet,VecDeque},fs,io::Read,path::{Component,Path,PathBuf}};

const MAX_SCAN_ENTRIES:usize=32768;
const MAX_DIRECTORIES:usize=1024;
const MAX_DEPTH:usize=64;

pub struct ProjectInput<'a>{
    /// Explicit local authorization boundary; never inferred from import patterns.
    pub workspace_root:&'a Path,
    /// Directory containing proj.yml.
    pub project_dir:&'a Path,
    /// Relative entry path within project_dir.
    pub entry:&'a Path,
    pub entry_source:&'a str,
    pub import_paths:&'a [String],
    /// Canonical existing local file paths with unsaved editor contents.
    pub buffers:&'a BTreeMap<PathBuf,String>,
}

#[derive(Debug)]
pub struct PreparedProject{
    pub source:ProjectSource,
    /// Local diagnostic mapping only; never included in the guest source manifest.
    pub files:BTreeMap<String,PathBuf>,
    pub directories:Vec<PathBuf>,
}

/// Prepare once and pass the same immutable source to validation and execution.
pub fn prepare(input:ProjectInput<'_>)->Result<PreparedProject,String>{
    let root=input.workspace_root.canonicalize().map_err(string)?;
    let base=input.project_dir.canonicalize().map_err(string)?;
    if !root.is_dir()||!base.is_dir()||!base.starts_with(&root){
        return Err("Project directory is outside the authorized workspace".into());
    }
    let entry=logical_entry(input.entry)?;
    let entry_file=checked_file(&base.join(input.entry),&root)?;
    if input.entry_source.trim().is_empty()||input.entry_source.len()>MAX_PROJECT_SOURCE_BYTES{
        return Err("Invalid or oversized project entry source".into());
    }
    let mut budget=MAX_SCAN_ENTRIES;
    let directories=expand_paths(&root,&base,input.import_paths,&mut budget)?;
    let reserved=reserved_roots().map_err(string)?;
    // Index filenames, not source contents. Ordered directory precedence is retained.
    let mut index=BTreeMap::new();
    for dir in &directories{
        for child in children(dir,&mut budget)?{
            let path=child.path();
            if path.extension().and_then(|v|v.to_str())!=Some("py"){continue;}
            let Some(name)=path.file_stem().and_then(|v|v.to_str())else{continue;};
            if name=="__init__"||!valid_name(name)||name.contains('.') {continue;}
            let kind=child.file_type().map_err(string)?;
            if kind.is_symlink(){return Err(format!("Symlink module is not supported: {}",path.display()));}
            if !kind.is_file(){continue;}
            if reserved.contains(&name.to_ascii_lowercase()){
                return Err(format!("Reserved Python module name: {name}"));
            }
            index.entry(name.to_owned()).or_insert(path);
        }
    }
    let mut files=BTreeMap::from([(entry.clone(),entry_file)]);
    let mut pending=VecDeque::from([(entry.clone(),input.entry_source.to_owned())]);
    let mut modules=BTreeMap::new();
    let mut bytes=input.entry_source.len();
    while let Some((logical,source))=pending.pop_front(){
        for name in imports(&source).map_err(|error|format!("{logical}: {error}"))?{
            let root_name=name.split('.').next().unwrap();
            if reserved.contains(&root_name.to_ascii_lowercase()){continue;}
            if name.contains('.'){
                return Err(format!("{logical}: dotted local import {name} is not supported by the flat-module preprocessor"));
            }
            if modules.contains_key(&name){continue;}
            if modules.len()>=MAX_PROJECT_MODULES{return Err("Project module count exceeded".into());}
            let path=index.get(&name).ok_or_else(||format!("{logical}: missing or unsupported import {name}"))?;
            let path=checked_file(path,&root)?;
            let remaining=MAX_PROJECT_SOURCE_BYTES-bytes;
            let source=if let Some(buffer)=input.buffers.get(&path){
                if buffer.len()>remaining{return Err("Project source size exceeded".into());}
                buffer.clone()
            }else{
                read_source(&path,remaining)?
            };
            bytes+=source.len();
            let module_path=format!("{name}.py");
            if files.contains_key(&module_path){return Err(format!("Duplicate logical project file: {module_path}"));}
            files.insert(module_path.clone(),path);
            // Insert before traversing dependencies: cycles terminate at module identity.
            modules.insert(name.clone(),ProjectModule::Module{name,source:source.clone()});
            pending.push_back((module_path,source));
        }
    }
    let source=ProjectSource::new(entry,input.entry_source.to_owned(),modules.into_values().collect()).map_err(string)?;
    Ok(PreparedProject{source,files,directories})
}

fn logical_entry(path:&Path)->Result<String,String>{
    let mut parts=Vec::new();
    for part in path.components(){
        let Component::Normal(name)=part else{return Err("Entry must be project-relative".into());};
        parts.push(name.to_str().ok_or("Entry path is not UTF-8")?);
    }
    if parts.is_empty()||!parts.last().unwrap().ends_with(".py"){return Err("Expected Python entry file".into());}
    Ok(parts.join("/"))
}

fn checked_file(path:&Path,root:&Path)->Result<PathBuf,String>{
    let resolved=path.canonicalize().map_err(string)?;
    if resolved!=path||!resolved.starts_with(root)||!resolved.is_file(){
        return Err(format!("File is redirected or outside workspace: {}",path.display()));
    }
    Ok(resolved)
}

fn read_source(path:&Path,remaining:usize)->Result<String,String>{
    let mut bytes=Vec::new();
    fs::File::open(path).map_err(string)?.take(remaining as u64+1).read_to_end(&mut bytes).map_err(string)?;
    if bytes.len()>remaining{return Err("Project source size exceeded".into());}
    String::from_utf8(bytes).map_err(|_|format!("Source must be UTF-8: {}",path.display()))
}

#[derive(Default)]
struct Imports{names:BTreeSet<String>,unsupported:Option<String>}
impl Imports{
    fn add(&mut self,name:&str){
        if name.split('.').next()==Some("importlib"){
            self.unsupported=Some("Dynamic importlib lookup is not supported by project preprocessing".into());
        }
        self.names.insert(name.to_owned());
    }
}
impl<'a> Visitor<'a> for Imports{
    fn visit_stmt(&mut self,stmt:&'a Stmt){
        match stmt{
            Stmt::Import(node)=>for alias in &node.names{self.add(alias.name.as_str());},
            Stmt::ImportFrom(node)=>{
                if node.level!=0{
                    self.unsupported=Some("Relative imports require package preprocessing, not supported in this flat-file contract".into());
                }else if let Some(name)=&node.module{self.add(name.as_str());}
            },
            _=>(),
        }
        walk_stmt(self,stmt);
    }
    fn visit_expr(&mut self,expr:&'a Expr){
        match expr{
            Expr::Name(node) if node.id.as_str()=="__import__"=>
                self.unsupported=Some("Dynamic __import__ lookup is not supported".into()),
            Expr::Attribute(node) if node.attr.as_str()=="__import__"=>
                self.unsupported=Some("Dynamic __import__ lookup is not supported".into()),
            _=>(),
        }
        walk_expr(self,expr);
    }
}
fn imports(source:&str)->Result<BTreeSet<String>,String>{
    let parsed=ruff_python_parser::parse_module(source).map_err(string)?;
    let mut visitor=Imports::default();
    for stmt in &parsed.syntax().body{visitor.visit_stmt(stmt);}
    if let Some(error)=visitor.unsupported{return Err(error);}
    Ok(visitor.names)
}

fn expand_paths(root:&Path,base:&Path,patterns:&[String],budget:&mut usize)->Result<Vec<PathBuf>,String>{
    if patterns.len()>128{return Err("Too many import path patterns".into());}
    let mut directories=Vec::new();
    let mut seen=BTreeSet::new();
    for raw in patterns{
        if raw.is_empty()||raw.len()>4096||raw.starts_with(['/', '~'])||raw.contains(['\\', ':'])||raw.chars().any(char::is_control){
            return Err(format!("Invalid portable relative import path: {raw}"));
        }
        let mut parts:Vec<String>=base.strip_prefix(root).map_err(string)?.components().map(|c|
            c.as_os_str().to_str().map(str::to_owned).ok_or("Workspace path is not UTF-8")).collect::<Result<_,_>>()?;
        let mut wildcard=false;
        for part in raw.split('/'){
            match part{
                ""|"."=>(),
                ".." if !wildcard=>{if parts.pop().is_none(){return Err(format!("Import path escapes workspace: {raw}"));}},
                ".."=>return Err(format!("Parent after wildcard is not supported: {raw}")),
                _=>{
                    if has_glob(part){wildcard=true;Pattern::new(part).map_err(string)?;}
                    parts.push(part.to_owned());
                }
            }
        }
        if parts.len()>MAX_DEPTH{return Err("Import path depth exceeded".into());}
        let mut matches=BTreeSet::new();
        expand_at(root,&parts,0,budget,&mut matches)?;
        if matches.is_empty(){return Err(format!("No directories match {raw}"));}
        for path in matches{
            if seen.insert(path.clone()){
                directories.push(path);
                if directories.len()>MAX_DIRECTORIES{return Err("Import directory count exceeded".into());}
            }
        }
    }
    Ok(directories)
}
fn has_glob(part:&str)->bool{part.contains(['*','?','['])}
fn children(dir:&Path,budget:&mut usize)->Result<Vec<fs::DirEntry>,String>{
    let mut entries=Vec::new();
    for entry in fs::read_dir(dir).map_err(string)?{
        *budget=budget.checked_sub(1).ok_or("Project directory scan limit exceeded")?;
        entries.push(entry.map_err(string)?);
    }
    entries.sort_by_key(|entry|entry.file_name());
    Ok(entries)
}
fn directory(path:&Path)->Result<bool,String>{
    let meta=match fs::symlink_metadata(path){
        Ok(meta)=>meta,
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(false),
        Err(e)=>return Err(string(e)),
    };
    if meta.file_type().is_symlink()||!meta.is_dir(){return Ok(false);}
    if path.canonicalize().map_err(string)?!=path{return Ok(false);}
    Ok(true)
}
fn expand_at(dir:&Path,parts:&[String],depth:usize,budget:&mut usize,out:&mut BTreeSet<PathBuf>)->Result<(),String>{
    if depth>MAX_DEPTH{return Err("Import directory depth exceeded".into());}
    let Some((part,rest))=parts.split_first()else{
        out.insert(dir.to_owned());
        if out.len()>MAX_DIRECTORIES{return Err("Import directory count exceeded".into());}
        return Ok(());
    };
    if part=="**"{
        expand_at(dir,rest,depth,budget,out)?;
        for child in children(dir,budget)?{
            if child.file_name().to_string_lossy().starts_with('.') {continue;}
            if directory(&child.path())?{expand_at(&child.path(),parts,depth+1,budget,out)?;}
        }
    }else if has_glob(part){
        let pattern=Pattern::new(part).map_err(string)?;
        let options=MatchOptions{case_sensitive:!cfg!(windows),require_literal_separator:true,require_literal_leading_dot:true};
        for child in children(dir,budget)?{
            let name=child.file_name();
            if name.to_str().is_some_and(|s|pattern.matches_with(s,options))&&directory(&child.path())?{
                expand_at(&child.path(),rest,depth+1,budget,out)?;
            }
        }
    }else{
        let child=dir.join(part);
        if directory(&child)?{expand_at(&child,rest,depth+1,budget,out)?;}
    }
    Ok(())
}
fn string(error:impl std::fmt::Display)->String{error.to_string()}

#[cfg(test)]
mod tests{
    use super::*;
    use std::sync::atomic::{AtomicU64,Ordering};
    static NEXT:AtomicU64=AtomicU64::new(0);
    struct Fixture(PathBuf);
    impl Fixture{
        fn new()->Self{
            let dir=std::env::temp_dir().join(format!("forge-preprocessor-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            fs::create_dir(&dir).unwrap();
            Self(dir.canonicalize().unwrap())
        }
        fn write(&self,path:&str,source:&str){
            let path=self.0.join(path);fs::create_dir_all(path.parent().unwrap()).unwrap();fs::write(path,source).unwrap();
        }
    }
    impl Drop for Fixture{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}

    #[test]
    fn exact_order_closure_and_buffers(){
        let f=Fixture::new();
        f.write("models/assembly/cbpf/model.py","pass");
        f.write("models/a/cbpf/Helper.py","import Dimensions\nvalue = 1\n");
        f.write("models/b/cbpf/Helper.py","raise RuntimeError('wrong precedence')\n");
        f.write("models/a/cbpf/Dimensions.py","import Helper\n");
        f.write("models/a/cbpf/Unused.py","not valid Python!");
        let base=f.0.join("models/assembly/cbpf");
        let paths=["../../**/cbpf".into(),"../../a/cbpf".into()];
        let helper=f.0.join("models/a/cbpf/Helper.py");
        let overlay="import Dimensions\nvalue = 4\n";
        let buffers=BTreeMap::from([(helper.clone(),overlay.into())]);
        let result=prepare(ProjectInput{workspace_root:&f.0,project_dir:&base,entry:Path::new("model.py"),
            entry_source:"from cbpf import Box\n# import Unused\nif True:\n    import Helper as h\n",import_paths:&paths,buffers:&buffers}).unwrap();
        assert_eq!(result.directories.len(),3);
        assert_eq!(result.files.len(),3);
        assert_eq!(result.files["Helper.py"],helper);
        assert_eq!(result.source.modules().iter().map(ProjectModule::name).collect::<Vec<_>>(),["Dimensions","Helper"]);
        assert_eq!(result.source.modules()[1].source(),Some(overlay));
        assert_eq!(ProjectSource::decode(&result.source.encode()).unwrap(),result.source);
    }

    #[test]
    fn missing_dynamic_relative_shadow_and_escape(){
        let f=Fixture::new();
        f.write("project/model.py","pass");
        f.write("helpers/Other.py","pass");
        let base=f.0.join("project");
        let buffers=BTreeMap::new();
        let run=|source:&str,paths:&[String]|prepare(ProjectInput{workspace_root:&f.0,project_dir:&base,
            entry:Path::new("model.py"),entry_source:source,import_paths:paths,buffers:&buffers});
        let paths=["../helpers".into()];
        for (source,message) in [("import Missing","missing"),("from . import Other","Relative"),("import importlib","Dynamic"),("__import__('Other')","Dynamic"),("import Other.more","dotted") ]{
            assert!(run(source,&paths).unwrap_err().contains(message));
        }
        assert!(run("pass",&["../../outside".into()]).unwrap_err().contains("escapes"));
        assert!(run("pass",&["../nonexistent/**".into()]).unwrap_err().contains("No directories"));
        f.write("helpers/cbpf.py","pass");
        assert!(run("pass",&paths).unwrap_err().contains("Reserved"));
    }
}

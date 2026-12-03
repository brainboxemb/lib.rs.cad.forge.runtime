//! Pure compiler check shared by isolated runtime adapters. Never evaluates source.
use rustpython_vm::compiler::{self, CompileError, CompileOpts, Mode};
use serde_json::{Value,json};

/// Compile the already bounded UTF-8 input; discard the code object immediately.
/// The caller owns resource bounds and must not run this as untrusted native code.
pub(crate) fn check(source:&str,filename:&str)->Value{
    match compiler::compile(source,Mode::Exec,filename,CompileOpts::default()){
        Ok(_)=>json!({"stage":"syntax","ok":true,"diagnostics":[]}),
        Err(error)=>{
            let (line,column)=error.python_location();
            let end=error.python_end_location();
            let codegen=matches!(&error,CompileError::Codegen(_));
            let (code,status)=if matches!(&error,CompileError::Codegen(e)
                if matches!(&e.error,compiler::codegen::error::CodegenErrorType::RecursionError)){
                ("PYTHON_COMPILER_LIMIT","unavailable")
            }else if codegen{("PYTHON_COMPILE","invalid")}else{("PYTHON_SYNTAX","invalid")};
            // Upstream Parse positions are Unicode scalars, Codegen positions
            // use UTF-8 byte offsets. Convert only on a known character boundary.
            let column=column_at(source,line,column,codegen);
            let end_line=end.and_then(|(l,_)|(l>0).then_some(l));
            let end_column=end.and_then(|(l,c)|column_at(source,l,c,codegen));
            json!({"stage":"syntax","ok":false,"status":status,"diagnostics":[{
                "code":code,"severity":"error","message":error.to_string().chars().take(2048).collect::<String>(),
                "location":{"path":filename,"line":(line>0).then_some(line),"column":column,
                    "end_line":end_line,"end_column":end_column}
            }]})
        }
    }
}

fn column_at(source:&str,line:usize,column:usize,byte_based:bool)->Option<usize>{
    if line==0||column==0{return None;}
    if !byte_based{return Some(column);}
    let text=source.split('\n').nth(line-1)?;
    text.get(..column-1).map(|prefix|prefix.chars().count()+1)
}

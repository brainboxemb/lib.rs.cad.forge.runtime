//! Deprecated compatibility adapters; regular consumers use Runtime.
use crate::staged_box::{BoxTransaction,DesktopBinding,StageCommand};
use crate::staged_contract::Failure;
use crate::named_policy::{NamedCommand,NamedTransaction,BackendIdentity};
use crate::host_core::{PythonHost,Input,Transaction,Peer,Execution,mediate,EXPORTS,PROJECT_EXPORTS,MAX_SOURCE};
pub use crate::host_core::check_import;
pub use crate::named_callback::{INPUT_MAX,OUTPUT_MAX};
use std::time::Duration;
use wasmtime::Caller;

pub type State<P,T=BoxTransaction>=crate::host_core::State<P,T>;

/// A trusted adapter receives only a policy-approved command. It must enforce
/// the supplied end-to-end deadline (including host transport) and discard its
/// staging transaction on any failure. A WASM epoch cannot interrupt a blocking
/// native callback. Named commands are authorized before dispatch; no guest
/// filesystem path or document ID is granted by the experimental policies.
pub trait StagePeer<C=StageCommand>:'static{
    fn call(&mut self,command:C,remaining:Duration)->Result<Vec<u8>,Failure>;
}

impl<C,P:StagePeer<C>> Peer<C> for P{
    fn call(&mut self,command:C,remaining:Duration)->Result<Vec<u8>,Failure>{StagePeer::call(self,command,remaining)}
}

/// Experimental named peer: trusted owner supplies its checked backend identity.
/// No ambient document access or publication is authorized by this interface.
pub trait NamedPeer:StagePeer<NamedCommand>{
    fn backend_identity(&self)->BackendIdentity;
}

impl Transaction for BoxTransaction{
    type Command=StageCommand;
    fn failure(&self)->Option<Failure>{self.failure()}
    fn begin(&mut self,name:&str,raw:&[u8])->Result<(StageCommand,Duration),Failure>{self.begin(name,raw)}
    fn complete(&mut self,raw:Result<&[u8],Failure>)->Result<(),Failure>{self.complete(raw)}
    fn engine_finished(&mut self,successful:bool)->Result<(),Failure>{self.engine_finished(successful)}
    fn abort(&mut self,reason:Failure){self.abort(reason)}
}

impl Transaction for NamedTransaction{
    type Command=NamedCommand;
    fn failure(&self)->Option<Failure>{self.failure()}
    fn begin(&mut self,name:&str,raw:&[u8])->Result<(NamedCommand,Duration),Failure>{self.begin(name,raw)}
    fn complete(&mut self,raw:Result<&[u8],Failure>)->Result<(),Failure>{self.complete(raw)}
    fn engine_finished(&mut self,successful:bool)->Result<(),Failure>{self.engine_finished(successful)}
    fn abort(&mut self,reason:Failure){self.abort(reason)}
}

/// Common checked callback used by the actual WAT and RustPython gates.
pub fn callback<P:StagePeer>(caller:Caller<'_,State<P>>,name:u32,name_len:u32,ptr:u32,len:u32,out:u32,cap:u32)->i32{
    mediate::<P,BoxTransaction>(caller,name,name_len,ptr,len,out,cap)
}

/// Reusable fixed guest host. The owner executes on the qualified 32 MiB native
/// worker stack. One &mut run at a time prevents overlapping epoch watchdogs.
pub struct FixedPythonHost(PythonHost);
/// Internal source-policy qualification on the sole ABI 3 execution guest.
pub struct SourcePythonHost(PythonHost);
pub type FixedRun<P,T=BoxTransaction>=Execution<P,T>;

impl FixedPythonHost{
    pub fn new(bytes:&[u8])->Result<Self,String>{Ok(Self(PythonHost::new_fixed(bytes)?))}
    pub fn exports(&self)->&[&str]{&EXPORTS}
    pub fn run<P:StagePeer>(&mut self,index:u32,binding:DesktopBinding,peer:P)->Result<FixedRun<P>,String>{
        self.0.run(Input::Fixed(index),BoxTransaction::new(binding),peer)
    }
}
impl SourcePythonHost{
    pub fn new(bytes:&[u8])->Result<Self,String>{Ok(Self(PythonHost::new_project(bytes)?))}
    pub fn exports(&self)->&[&str]{&PROJECT_EXPORTS}
    pub fn run<P:StagePeer>(&mut self,source:&[u8],binding:DesktopBinding,peer:P)->Result<FixedRun<P>,String>{
        self.run_source(source,BoxTransaction::new(binding),peer)
    }

    /// Explicit experimental capability. The resulting transaction cannot publish.
    pub fn run_with_length_parameters<P:StagePeer>(&mut self,source:&[u8],binding:DesktopBinding,peer:P)->Result<FixedRun<P>,String>{
        self.run_source(source,BoxTransaction::with_length_parameters(binding),peer)
    }

    /// Explicit experimental top-hole capability. No publication.
    pub fn run_with_top_holes<P:StagePeer>(&mut self,source:&[u8],binding:DesktopBinding,peer:P)->Result<FixedRun<P>,String>{
        self.run_source(source,BoxTransaction::with_top_holes(binding),peer)
    }

    /// Same guest, limits and callback transport; explicit experimental named policy.
    /// A successful result grants no publication authority.
    pub fn run_named<P:NamedPeer>(&mut self,source:&[u8],peer:P)->Result<FixedRun<P,NamedTransaction>,String>{
        let policy=NamedTransaction::new(peer.backend_identity()).map_err(|e|format!("Backend identity rejected: {e:?}"))?;
        self.run_source(source,policy,peer)
    }

    fn run_source<P,T>(&mut self,source:&[u8],policy:T,peer:P)->Result<FixedRun<P,T>,String>
    where T:Transaction,P:StagePeer<T::Command>{
        if source.is_empty()||source.len()>MAX_SOURCE||
            std::str::from_utf8(source).map_or(true,|s|s.trim().is_empty()){
            return Err("Invalid model source".into());
        }
        self.0.run(Input::Source(source),policy,peer)
    }
}

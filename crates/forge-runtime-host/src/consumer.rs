//! Public consumer facade. No CAD command names, schemas or geometry in the host.
use crate::host_core::{PythonHost,Input,Transaction,DeclaredCall,Peer,FUEL,MEMORY,MAX_SOURCE,MAX_RESULT,TIMEOUT};
use crate::named_callback::{NAME_MAX,INPUT_MAX,INPUT_MAX_CONFIGURABLE,OUTPUT_MAX};
use crate::staged_contract::{Failure,strict_json};
use crate::transport_limits::{MAX_REQUEST,MAX_REPLY};
use crate::project_source::ProjectSource;
pub use serde_json::Value;
use serde_json::json;
use sha2::{Digest,Sha256};
use std::{io::{self,Write},sync::{Arc,Mutex,atomic::{AtomicU64,Ordering}},
    time::{Duration,Instant}};

/// ABI identity of the qualified source-execution guest.
pub const SOURCE_ABI:u32=1;
/// Negotiated transport source-execution guest ABI.
pub const TRANSPORT_ABI:u32=2;
/// Candidate project source execution with negotiated transport.
pub const PROJECT_ABI:u32=3;
const INVENTORY:&str=include_str!("../../../runtime/sources.json");
static RUN_ID:AtomicU64=AtomicU64::new(1);

#[derive(Clone,Debug)]
pub struct GuestIdentity{
    /// Exact revision from the trusted distribution manifest.
    pub runtime_revision:String,
    pub forge_revision:String,
    pub sha256:String,
    pub abi:u32,
}

#[derive(Clone,Debug)]
pub struct RunLimits{
    pub timeout:Duration,
    pub max_calls:usize,
    pub max_exchange_bytes:usize,
    pub max_json_depth:usize,
}
impl Default for RunLimits{
    fn default()->Self{Self{timeout:TIMEOUT,max_calls:1024,max_exchange_bytes:16*1024*1024,max_json_depth:32}}
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct TransportLimits{
    pub max_request_bytes:usize,
    pub max_reply_bytes:usize,
}
impl Default for TransportLimits{
    fn default()->Self{Self{max_request_bytes:MAX_REQUEST as usize,max_reply_bytes:MAX_REPLY as usize}}
}

#[derive(Clone,Debug)]
pub struct RuntimeConfig{
    pub guest:GuestIdentity,
    pub limits:RunLimits,
    /// Maximum bytes of a single optional event payload. Zero means metadata only.
    pub event_payload_bytes:usize,
}
impl RuntimeConfig{
    pub fn new(guest:GuestIdentity)->Self{Self{guest,limits:RunLimits::default(),event_payload_bytes:0}}
}

#[derive(Clone,Debug)]
pub struct RuntimeInfo{
    pub version:&'static str,
    pub guest:GuestIdentity,
    pub limits:RunLimits,
    pub max_source_bytes:usize,
    pub max_result_bytes:usize,
    pub max_command_name_bytes:usize,
    pub max_request_bytes:usize,
    pub max_reply_bytes:usize,
    pub memory_limit_bytes:usize,
    pub fuel_limit:u64,
    pub load_duration:Duration,
}

#[derive(Debug)]
pub enum InitError{Configuration,GuestIdentity,Module(String)}
impl std::fmt::Display for InitError{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{write!(f,"{self:?}")}
}
impl std::error::Error for InitError{}

pub struct RunRequest<'a>{
    pub source:&'a str,
    pub correlation_id:Option<&'a str>,
}

pub struct ProjectRunRequest<'a>{
    pub project:&'a ProjectSource,
    pub correlation_id:Option<&'a str>,
}

#[derive(Clone,Debug)]
pub struct CommandRequest{
    pub command:String,
    pub params:Value,
}
#[derive(Clone,Debug)]
pub struct CallContext{
    pub run_id:String,
    pub correlation_id:Option<String>,
    pub call_id:usize,
    pub deadline:Instant,
}
impl CallContext{
    pub fn remaining(&self)->Duration{self.deadline.saturating_duration_since(Instant::now())}
}

#[derive(Debug)]
pub enum HandlerError{Denied(String),Failed(String),Timeout}

/// Trusted consumer owns authorization, native I/O deadline, session and rollback.
/// A JSON result is protocol data, not permission to publish.
pub trait CommandHandler:Send+'static{
    fn call(&mut self,request:CommandRequest,context:CallContext)->Result<Value,HandlerError>;
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum RunStatus{
    Completed,InvalidRequest,InvalidTransport,LimitExceeded,Denied,HandlerFailed,
    Timeout,GuestFailed,GuestTrap,InternalError,
}
impl RunStatus{
    pub fn as_str(self)->&'static str{match self{
        Self::Completed=>"completed",Self::InvalidRequest=>"invalid_request",
        Self::InvalidTransport=>"invalid_transport",Self::LimitExceeded=>"limit_exceeded",
        Self::Denied=>"denied",Self::HandlerFailed=>"handler_failed",Self::Timeout=>"timeout",
        Self::GuestFailed=>"guest_failed",Self::GuestTrap=>"guest_trap",Self::InternalError=>"internal_error",
    }}
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum EventKind{
    RunStarted,Phase,CommandAttempt,CommandRequest,CommandResponse,
    CommandDenied,CommandError,CommandTimeout,GuestLog,GuestDiagnostic,RunCompleted,RunFailed,
}
impl EventKind{
    pub fn as_str(self)->&'static str{match self{
        Self::RunStarted=>"run.started",Self::Phase=>"run.phase",
        Self::CommandAttempt=>"command.attempt",Self::CommandRequest=>"command.request",
        Self::CommandResponse=>"command.response",Self::CommandDenied=>"command.denied",
        Self::CommandError=>"command.error",Self::CommandTimeout=>"command.timeout",
        Self::GuestLog=>"guest.log",Self::GuestDiagnostic=>"guest.diagnostic",
        Self::RunCompleted=>"run.completed",Self::RunFailed=>"run.failed",
    }}
}

#[derive(Clone,Debug)]
pub struct RuntimeEvent{
    pub run_id:String,
    pub correlation_id:Option<String>,
    pub sequence:u64,
    pub elapsed:Duration,
    pub kind:EventKind,
    pub call_id:Option<usize>,
    pub command:Option<String>,
    pub details:Value,
    pub payload:Option<Value>,
    pub payload_omitted:bool,
}
impl RuntimeEvent{
    pub fn to_json(&self)->Value{json!({"run_id":self.run_id,"correlation_id":self.correlation_id,
        "sequence":self.sequence,"elapsed_us":micros(self.elapsed),"kind":self.kind.as_str(),
        "call_id":self.call_id,"command":self.command,"details":self.details,
        "payload":self.payload,"payload_omitted":self.payload_omitted})}
}

/// Synchronous ordered events; consumer owns persistence and redaction.
pub trait EventSink:Send+'static{fn on_event(&mut self,event:&RuntimeEvent);}
impl<F:FnMut(&RuntimeEvent)+Send+'static> EventSink for F{
    fn on_event(&mut self,event:&RuntimeEvent){self(event)}
}
pub struct NoEvents;
impl EventSink for NoEvents{fn on_event(&mut self,_:&RuntimeEvent){}}

#[derive(Clone,Debug,Default)]
pub struct RunMetrics{
    pub attempted:usize,
    pub dispatched:usize,
    pub delivered:usize,
    pub failed:usize,
    pub request_bytes:usize,
    pub response_bytes:usize,
    pub handler_time:Duration,
    pub fuel_used:Option<u64>,
    /// Final linear-memory size if the guest reached result extraction, not peak RSS.
    pub final_memory_bytes:Option<usize>,
}

#[derive(Debug)]
pub struct RunReport{
    pub run_id:String,
    pub correlation_id:Option<String>,
    pub status:RunStatus,
    pub duration:Duration,
    pub metrics:RunMetrics,
    /// Bounded guest-provided result, including buffered Python output if available.
    pub guest:Option<Value>,
    pub error:Option<String>,
    pub last_event_sequence:u64,
    pub events_dropped:usize,
    pub sink_failed:bool,
}
impl RunReport{
    pub fn completed(&self)->bool{self.status==RunStatus::Completed}
}

#[derive(Debug)]
pub struct ProbeReport{
    pub abi_loaded:bool,
    pub denial_observed:bool,
    pub python_forge_roundtrip:bool,
    pub recovery_observed:bool,
    pub duration:Duration,
    pub denial:RunReport,
    pub echo:RunReport,
}

/// One compiled module, one fresh isolated store per synchronous run.
/// Load/run on a consumer worker with the qualified 32 MiB native stack.
pub struct Runtime{host:PythonHost,info:RuntimeInfo,payload_bytes:usize}
impl Runtime{
    /// Caller supplies a trusted artifact manifest; hash and frozen Forge identity
    /// are checked here. A hash alone is not origin authentication.
    pub fn load(bytes:&[u8],config:RuntimeConfig)->Result<Self,InitError>{
        if matches!(config.guest.abi,TRANSPORT_ABI|PROJECT_ABI){
            Self::load_with_transport_limits(bytes,config,TransportLimits::default())
        }else{
            Self::load_with_request_limit(bytes,config,INPUT_MAX as usize)
        }
    }

    /// Explicit trusted consumer opt-in to a larger bounded request ceiling.
    /// No change to reply, aggregate, call, resource or authorization limits.
    pub fn load_with_request_limit(bytes:&[u8],config:RuntimeConfig,max_request_bytes:usize)->Result<Self,InitError>{
        if !(INPUT_MAX as usize..=INPUT_MAX_CONFIGURABLE as usize).contains(&max_request_bytes){
            return Err(InitError::Configuration);
        }
        Self::load_checked(bytes,config,TransportLimits{max_request_bytes,max_reply_bytes:OUTPUT_MAX as usize})
    }

    /// Explicit transport configuration requires a matching negotiated ABI 2 or 3 guest.
    pub fn load_with_transport_limits(bytes:&[u8],config:RuntimeConfig,limits:TransportLimits)->Result<Self,InitError>{
        if !matches!(config.guest.abi,TRANSPORT_ABI|PROJECT_ABI){return Err(InitError::Configuration);}
        Self::load_checked(bytes,config,limits)
    }
    fn load_checked(bytes:&[u8],config:RuntimeConfig,transport:TransportLimits)->Result<Self,InitError>{
        let started=Instant::now();
        let TransportLimits{max_request_bytes,max_reply_bytes}=transport;
        let (req_max,reply_max)=if matches!(config.guest.abi,TRANSPORT_ABI|PROJECT_ABI){(MAX_REQUEST,MAX_REPLY)}
            else{(INPUT_MAX_CONFIGURABLE,OUTPUT_MAX)};
        if !(INPUT_MAX as usize..=req_max as usize).contains(&max_request_bytes)
            ||!(OUTPUT_MAX as usize..=reply_max as usize).contains(&max_reply_bytes){
            return Err(InitError::Configuration);
        }
        let l=&config.limits;
        if l.timeout.is_zero()||l.timeout>TIMEOUT||!(1..=4096).contains(&l.max_calls)
            ||!(1..=64*1024*1024).contains(&l.max_exchange_bytes)||!(1..=64).contains(&l.max_json_depth)
            ||config.event_payload_bytes>OUTPUT_MAX as usize{return Err(InitError::Configuration);}
        let expected:Value=serde_json::from_str(INVENTORY).map_err(|_|InitError::GuestIdentity)?;
        if !matches!(config.guest.abi,SOURCE_ABI|TRANSPORT_ABI|PROJECT_ABI)||!hex(&config.guest.runtime_revision,40)
            ||expected["forge"]["commit"].as_str()!=Some(config.guest.forge_revision.as_str())
            ||bytes.len()>80*1024*1024||sha(bytes)!=config.guest.sha256{
            return Err(InitError::GuestIdentity);
        }
        let host=match config.guest.abi{PROJECT_ABI=>PythonHost::new_project(bytes),TRANSPORT_ABI=>PythonHost::new_transport(bytes),_=>PythonHost::new(bytes,true)}.map_err(InitError::Module)?;
        Ok(Self{host,payload_bytes:config.event_payload_bytes,info:RuntimeInfo{
            version:env!("CARGO_PKG_VERSION"),guest:config.guest,limits:config.limits,
            max_source_bytes:MAX_SOURCE,max_result_bytes:MAX_RESULT,max_command_name_bytes:NAME_MAX as usize,
            max_request_bytes,max_reply_bytes,
            memory_limit_bytes:MEMORY,fuel_limit:FUEL,load_duration:started.elapsed(),
        }})
    }

    pub fn info(&self)->&RuntimeInfo{&self.info}

    /// Takes owned handler/sink (shared consumer handles are suitable). No
    /// handler is manufactured by Runtime; no native fallback or automatic retry.
    pub fn run<H:CommandHandler,E:EventSink>(&mut self,request:RunRequest<'_>,handler:H,sink:E)->RunReport{
        let source_valid=!request.source.trim().is_empty()&&request.source.len()<=MAX_SOURCE;
        self.run_input(Input::Source(request.source.as_bytes()),request.correlation_id,source_valid,
            json!({"source_bytes":request.source.len(),"source_sha256":source_valid.then(||sha(request.source.as_bytes()))}),handler,sink)
    }

    /// Candidate project run; caller provides a complete authorized immutable snapshot.
    pub fn run_project<H:CommandHandler,E:EventSink>(&mut self,request:ProjectRunRequest<'_>,handler:H,sink:E)->RunReport{
        let wire=request.project.encode();
        let valid=self.info.guest.abi==PROJECT_ABI&&!request.project.entry_source().trim().is_empty();
        self.run_input(Input::Project(&wire),request.correlation_id,valid,
            json!({"project_sha256":sha(&wire),"project_wire_bytes":wire.len(),
                "source_bytes":request.project.source_bytes(),"module_count":request.project.modules().len()}),handler,sink)
    }

    fn run_input<H:CommandHandler,E:EventSink>(&mut self,input:Input<'_>,correlation:Option<&str>,input_valid:bool,
        mut identity:Value,handler:H,sink:E)->RunReport{
        let correlation_valid=correlation.is_none_or(|id|id.len()<=128);
        let correlation_id=correlation.filter(|id|id.len()<=128).map(str::to_owned);
        let trace=Arc::new(Mutex::new(Trace::new(correlation_id,self.info.limits.clone(),self.payload_bytes,sink)));
        let metadata=json!({
            "runtime_version":self.info.version,"guest_sha256":self.info.guest.sha256,
            "forge_revision":self.info.guest.forge_revision,"abi":self.info.guest.abi,
            "max_command_name_bytes":self.info.max_command_name_bytes,"max_request_bytes":self.info.max_request_bytes,
            "max_reply_bytes":self.info.max_reply_bytes,"max_calls":self.info.limits.max_calls,
            "max_exchange_bytes":self.info.limits.max_exchange_bytes,"max_json_depth":self.info.limits.max_json_depth,
            "timeout_us":micros(self.info.limits.timeout)
        });
        identity.as_object_mut().expect("internal identity").extend(metadata.as_object().expect("internal metadata").clone());
        trace.lock().unwrap().emit(EventKind::RunStarted,identity,None,true);
        if !input_valid||!correlation_valid{
            let mut t=trace.lock().unwrap();
            let message=if matches!(input,Input::Project(_))&&self.info.guest.abi!=PROJECT_ABI{
                "Project source requires ABI 3"
            }else{"Invalid source or correlation ID"};
            t.fail(RunStatus::InvalidRequest,message);
            return t.finish(None);
        }
        let boundary=Boundary{trace:trace.clone(),failure:None,request_limit:self.info.max_request_bytes as u32,reply_limit:self.info.max_reply_bytes as u32};
        let peer=HandlerPeer{handler,trace:trace.clone(),reply_limit:self.info.max_reply_bytes};
        let result=self.host.run(input,boundary,peer);
        let mut t=trace.lock().unwrap();
        match result{
            Ok(run)=>{
                t.metrics.fuel_used=Some(run.fuel_used);
                t.metrics.final_memory_bytes=run.memory_bytes;
                match run.guest{
                    Ok(guest)=>{
                        if !guest["ok"].as_bool().unwrap_or(false){
                            t.fail(RunStatus::GuestFailed,"Guest reported execution failure");
                        }
                        t.finish(Some(guest))
                    },
                    Err(error)=>{
                        let status=if t.remaining().is_zero()||matches!(run.trap,Some(wasmtime::Trap::Interrupt)){RunStatus::Timeout}
                            else if matches!(run.trap,Some(wasmtime::Trap::OutOfFuel|wasmtime::Trap::StackOverflow))||run.fuel_used>=FUEL{RunStatus::LimitExceeded}
                            else if run.partial_guest.is_some(){RunStatus::GuestFailed}
                            else if run.trap.is_some(){RunStatus::GuestTrap}
                            else{RunStatus::InvalidTransport};
                        t.fail(status,&error);
                        t.finish(run.partial_guest)
                    },
                }
            },
            Err(error)=>{
                t.fail(RunStatus::InternalError,&error);
                t.finish(None)
            },
        }
    }

    /// Backend-neutral probe of the actual Python/Forge source guest and named
    /// callback. An intentional final diagnostic marker avoids creating CAD.
    pub fn probe<E:EventSink>(&mut self,sink:E)->ProbeReport{
        const SOURCE:&str="import cbpf\nimport json\nfrom _forge_host import call\nassert json.loads(call('runtime.probe','{\"echo\":[1,true,null]}')) == [1,True,None]\nraise RuntimeError('FORGE_RUNTIME_PROBE_COMPLETE')\n";
        let started=Instant::now();
        let sink=Arc::new(Mutex::new(sink));
        let denial=self.run(RunRequest{source:SOURCE,correlation_id:Some("probe-denial")},ProbePeer{deny:true},SharedSink(sink.clone()));
        let echo=self.run(RunRequest{source:SOURCE,correlation_id:Some("probe-echo")},ProbePeer{deny:false},SharedSink(sink));
        let denial_observed=denial.status==RunStatus::Denied&&denial.metrics.dispatched==1&&denial.metrics.delivered==0;
        let python_forge_roundtrip=echo.status==RunStatus::GuestFailed&&echo.metrics.dispatched==1&&echo.metrics.delivered==1
            &&echo.guest.as_ref().is_some_and(|v|v.to_string().contains("FORGE_RUNTIME_PROBE_COMPLETE"));
        ProbeReport{abi_loaded:true,denial_observed,python_forge_roundtrip,
            recovery_observed:denial_observed&&python_forge_roundtrip,duration:started.elapsed(),denial,echo}
    }
}

struct ProbePeer{deny:bool}
impl CommandHandler for ProbePeer{
    fn call(&mut self,request:CommandRequest,_:CallContext)->Result<Value,HandlerError>{
        if self.deny||request.command!="runtime.probe"||request.params!=json!({"echo":[1,true,null]}){
            return Err(HandlerError::Denied("Probe denied".into()));
        }
        Ok(request.params["echo"].clone())
    }
}
struct SharedSink<E>(Arc<Mutex<E>>);
impl<E:EventSink> EventSink for SharedSink<E>{
    fn on_event(&mut self,event:&RuntimeEvent){self.0.lock().unwrap().on_event(event)}
}

struct Active{
    id:usize,name:Option<String>,started:Instant,request_bytes:usize,response_bytes:usize,
    response_payload:Option<Value>,rejection:Option<&'static str>,
}
struct Trace<E>{
    sink:E,run_id:String,correlation_id:Option<String>,started:Instant,deadline:Instant,
    limits:RunLimits,payload_bytes:usize,sequence:u64,dropped:usize,sink_failed:bool,
    first:Option<RunStatus>,error:Option<String>,metrics:RunMetrics,active:Option<Active>,exchange:usize,
}
impl<E:EventSink> Trace<E>{
    fn new(correlation_id:Option<String>,limits:RunLimits,payload_bytes:usize,sink:E)->Self{
        let started=Instant::now();
        let n=RUN_ID.fetch_add(1,Ordering::Relaxed);
        let mut random=[0u8;16];
        let run_id=if getrandom::fill(&mut random).is_ok(){
            random.iter().map(|b|format!("{b:02x}")).collect::<String>()
        }else{format!("{}-{n}",std::process::id())};
        Self{sink,run_id,correlation_id,started,deadline:started+limits.timeout,limits,payload_bytes,
            sequence:0,dropped:0,sink_failed:false,first:None,error:None,metrics:RunMetrics::default(),
            active:None,exchange:0}
    }
    fn remaining(&self)->Duration{self.deadline.saturating_duration_since(Instant::now())}
    fn fail(&mut self,status:RunStatus,message:&str){
        if self.first.is_none(){self.first=Some(status);self.error=Some(message.chars().take(1024).collect());}
    }
    fn charge(&mut self,bytes:usize)->bool{
        match self.exchange.checked_add(bytes).filter(|n|*n<=self.limits.max_exchange_bytes){
            Some(n)=>{self.exchange=n;true},None=>false,
        }
    }
    fn emit(&mut self,kind:EventKind,details:Value,payload:Option<&Value>,essential:bool){
        if self.sink_failed||(!essential&&self.sequence>=((self.limits.max_calls as u64)*3+16)){
            self.dropped=self.dropped.saturating_add(1);return;
        }
        let data=payload.filter(|v|self.payload_bytes>0&&bounded_json(v,self.payload_bytes).is_ok()).cloned();
        self.sequence+=1;
        let event=RuntimeEvent{run_id:self.run_id.clone(),correlation_id:self.correlation_id.clone(),
            sequence:self.sequence,elapsed:self.started.elapsed(),kind,
            call_id:self.active.as_ref().map(|a|a.id),command:self.active.as_ref().and_then(|a|a.name.clone()),
            details,payload_omitted:payload.is_some()&&data.is_none(),payload:data};
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(||self.sink.on_event(&event))).is_err(){
            self.sink_failed=true;
            self.dropped=self.dropped.saturating_add(1);
        }
    }
    fn mark_rejection(&mut self,category:&'static str){
        if let Some(active)=self.active.as_mut(){
            if active.rejection.is_none(){active.rejection=Some(category);}
        }
    }
    fn terminal_call(&mut self,success:bool){
        if let Some(active)=self.active.as_mut(){
            let kind=if success{EventKind::CommandResponse}else{match self.first{
                Some(RunStatus::Denied)=>EventKind::CommandDenied,
                Some(RunStatus::Timeout)=>EventKind::CommandTimeout,
                _=>EventKind::CommandError,
            }};
            let details=json!({"duration_us":micros(active.started.elapsed()),
                "request_bytes":active.request_bytes,"response_bytes":active.response_bytes,
                "rejection":active.rejection,"status":if success{"delivered"}else{self.first.unwrap_or(RunStatus::InternalError).as_str()}});
            let payload=active.response_payload.take();
            self.emit(kind,details,payload.as_ref(),false);
        }
        self.active=None;
    }
    fn finish(&mut self,guest:Option<Value>)->RunReport{
        if self.remaining().is_zero(){self.fail(RunStatus::Timeout,"Run deadline reached");}
        if self.active.is_some(){self.terminal_call(false);}
        if let Some(value)=guest.as_ref(){
            if let Some(log)=value.get("log"){
                self.emit(EventKind::GuestLog,json!({"buffered":true,"truncated":log["truncated"]}),Some(log),true);
            }
            if let Some(diagnostic)=value.get("diagnostic"){
                self.emit(EventKind::GuestDiagnostic,json!({"guest_provided":true}),Some(diagnostic),true);
            }
        }
        let status=self.first.unwrap_or(RunStatus::Completed);
        self.metrics.failed=self.metrics.attempted.saturating_sub(self.metrics.delivered);
        let kind=if status==RunStatus::Completed{EventKind::RunCompleted}else{EventKind::RunFailed};
        self.emit(kind,json!({"status":status.as_str(),"attempted":self.metrics.attempted,
            "dispatched":self.metrics.dispatched,"delivered":self.metrics.delivered,"failed":self.metrics.failed,
            "request_bytes":self.metrics.request_bytes,"response_bytes":self.metrics.response_bytes,
            "fuel_used":self.metrics.fuel_used,"final_memory_bytes":self.metrics.final_memory_bytes,"handler_us":micros(self.metrics.handler_time),
            "events_dropped":self.dropped}),None,true);
        RunReport{run_id:self.run_id.clone(),correlation_id:self.correlation_id.clone(),status,
            duration:self.started.elapsed(),metrics:self.metrics.clone(),guest,error:self.error.clone(),
            last_event_sequence:self.sequence,events_dropped:self.dropped,sink_failed:self.sink_failed}
    }
}

struct Boundary<E>{trace:Arc<Mutex<Trace<E>>>,failure:Option<Failure>,request_limit:u32,reply_limit:u32}
impl<E:EventSink> Transaction for Boundary<E>{
    type Command=CommandRequest;
    fn request_limit(&self)->u32{self.request_limit}
    fn reply_limit(&self)->u32{self.reply_limit}
    fn failure(&self)->Option<Failure>{self.failure}
    fn attempt(&mut self,declared:DeclaredCall){
        let mut t=self.trace.lock().unwrap();
        t.metrics.attempted=t.metrics.attempted.saturating_add(1);
        t.active=Some(Active{id:t.metrics.attempted,name:None,started:Instant::now(),
            request_bytes:0,response_bytes:0,response_payload:None,rejection:None});
        t.emit(EventKind::CommandAttempt,json!({
            "declared_name_bytes":declared.name_bytes,"declared_request_bytes":declared.request_bytes,
            "declared_reply_capacity_bytes":declared.reply_capacity_bytes,"request_limit_bytes":declared.request_limit_bytes
        }),None,false);
        if t.metrics.attempted>t.limits.max_calls{
            if self.failure.is_none(){
                self.failure=Some(Failure::Quota);
                t.mark_rejection("call_quota");
            }
            t.fail(RunStatus::LimitExceeded,"Callback attempt quota exceeded");
        }
    }
    fn blocked(&mut self){
        let mut t=self.trace.lock().unwrap();
        t.mark_rejection("prior_failure");
        t.terminal_call(false);
    }
    fn reject(&mut self,reason:Failure,category:&'static str){
        self.trace.lock().unwrap().mark_rejection(category);
        self.abort(reason);
    }
    fn begin(&mut self,name:&str,raw:&[u8])->Result<(CommandRequest,Duration),Failure>{
        let trace=self.trace.clone();
        let mut t=trace.lock().unwrap();
        if let Some(a)=t.active.as_mut(){a.name=Some(name.to_owned());a.request_bytes=raw.len();}
        t.metrics.request_bytes=t.metrics.request_bytes.saturating_add(raw.len());
        let remaining=t.remaining();
        if remaining.is_zero(){drop(t);self.abort(Failure::Timeout);return Err(Failure::Timeout);}
        if !t.charge(name.len()+raw.len()){drop(t);self.reject(Failure::Quota,"aggregate_quota");return Err(Failure::Quota);}
        let Some(params)=strict_json(raw,t.limits.max_json_depth).filter(Value::is_object) else{
            drop(t);self.reject(Failure::Policy,"request_json");return Err(Failure::Policy);
        };
        t.emit(EventKind::CommandRequest,json!({"request_bytes":raw.len()}),Some(&params),false);
        Ok((CommandRequest{command:name.to_owned(),params},remaining))
    }
    fn complete(&mut self,raw:Result<&[u8],Failure>)->Result<(),Failure>{
        let raw=match raw{Ok(raw)=>raw,Err(reason)=>{self.abort(reason);return Err(reason);}};
        let trace=self.trace.clone();
        let mut t=trace.lock().unwrap();
        if let Some(a)=t.active.as_mut(){a.response_bytes=raw.len();}
        t.metrics.response_bytes=t.metrics.response_bytes.saturating_add(raw.len());
        if t.remaining().is_zero(){drop(t);self.abort(Failure::Timeout);return Err(Failure::Timeout);}
        if !t.charge(raw.len()){drop(t);self.reject(Failure::Quota,"aggregate_quota");return Err(Failure::Quota);}
        let Some(value)=strict_json(raw,t.limits.max_json_depth) else{
            drop(t);self.reject(Failure::Host,"reply_json");return Err(Failure::Host);
        };
        if let Some(a)=t.active.as_mut(){a.response_payload=Some(value);}
        Ok(())
    }
    fn delivered(&mut self,_:usize){
        let mut t=self.trace.lock().unwrap();
        t.metrics.delivered+=1;t.terminal_call(true);
    }
    fn engine_finished(&mut self,_:bool)->Result<(),Failure>{
        if let Some(reason)=self.failure{return Err(reason);}
        let expired=self.trace.lock().unwrap().remaining().is_zero();
        if expired{self.abort(Failure::Timeout);return Err(Failure::Timeout);}
        Ok(())
    }
    fn abort(&mut self,reason:Failure){
        if self.failure.is_none(){self.failure=Some(reason);}
        let mut t=self.trace.lock().unwrap();
        let status=match reason{
            Failure::Policy=>RunStatus::InvalidTransport,Failure::Quota=>RunStatus::LimitExceeded,
            Failure::Timeout=>RunStatus::Timeout,Failure::Host=>RunStatus::HandlerFailed,
            _=>RunStatus::InternalError,
        };
        t.fail(status,"Callback boundary rejected exchange");
        t.terminal_call(false);
    }
    fn phase(&mut self,name:&'static str){self.trace.lock().unwrap().emit(EventKind::Phase,json!({"phase":name}),None,true);}
    fn timeout(&self)->Duration{self.trace.lock().unwrap().remaining()}
}

struct HandlerPeer<H,E>{handler:H,trace:Arc<Mutex<Trace<E>>>,reply_limit:usize}
impl<H:CommandHandler,E:EventSink> Peer<CommandRequest> for HandlerPeer<H,E>{
    fn call(&mut self,command:CommandRequest,_:Duration)->Result<Vec<u8>,Failure>{
        let ctx={
            let mut t=self.trace.lock().unwrap();
            if t.remaining().is_zero(){t.fail(RunStatus::Timeout,"Deadline before dispatch");return Err(Failure::Timeout);}
            t.metrics.dispatched+=1;
            CallContext{run_id:t.run_id.clone(),correlation_id:t.correlation_id.clone(),
                call_id:t.metrics.attempted,deadline:t.deadline}
        };
        let started=Instant::now();
        let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||self.handler.call(command,ctx)));
        let mut t=self.trace.lock().unwrap();
        t.metrics.handler_time+=started.elapsed();
        if t.remaining().is_zero(){t.fail(RunStatus::Timeout,"Handler exceeded deadline");return Err(Failure::Timeout);}
        match result{
            Ok(Ok(reply))=>match bounded_json(&reply,self.reply_limit){
                Ok(raw)=>Ok(raw),
                Err(_)=>{t.mark_rejection("reply_serialization_limit");
                    t.fail(RunStatus::LimitExceeded,"Reply exceeds transport bound");Err(Failure::Quota)}
            },
            Ok(Err(HandlerError::Denied(message)))=>{t.fail(RunStatus::Denied,&message);Err(Failure::Policy)},
            Ok(Err(HandlerError::Timeout))=>{t.fail(RunStatus::Timeout,"Handler timed out");Err(Failure::Timeout)},
            Ok(Err(HandlerError::Failed(message)))=>{t.fail(RunStatus::HandlerFailed,&message);Err(Failure::Host)},
            Err(_)=>{t.fail(RunStatus::HandlerFailed,"Handler panicked");Err(Failure::Host)},
        }
    }
}

struct BoundedWriter{data:Vec<u8>,limit:usize}
impl Write for BoundedWriter{
    fn write(&mut self,bytes:&[u8])->io::Result<usize>{
        if bytes.len()>self.limit.saturating_sub(self.data.len()){
            return Err(io::Error::other("JSON byte quota"));
        }
        self.data.extend_from_slice(bytes);Ok(bytes.len())
    }
    fn flush(&mut self)->io::Result<()>{Ok(())}
}
fn bounded_json(value:&Value,limit:usize)->Result<Vec<u8>,serde_json::Error>{
    let mut writer=BoundedWriter{data:Vec::new(),limit};
    serde_json::to_writer(&mut writer,value)?;
    Ok(writer.data)
}
fn hex(value:&str,length:usize)->bool{
    value.len()==length&&value.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))
}
fn sha(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
fn micros(duration:Duration)->u64{duration.as_micros().min(u64::MAX as u128) as u64}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn bounded_json_and_strict_envelope(){
        assert_eq!(bounded_json(&json!([1,true]),8).unwrap(),b"[1,true]");
        assert!(bounded_json(&json!([1,true]),7).is_err());
        assert!(strict_json(br#"{"a":1,"\u0061":2}"#,32).is_none());
        assert!(strict_json(br#"{"a":[[[0]]]}"#,2).is_none());
        assert_eq!(strict_json(br#"[true,null]"#,32),Some(json!([true,null])));
    }
    #[test]
    fn event_metadata_payload_bounds_and_first_failure(){
        let events=Arc::new(Mutex::new(Vec::new()));
        let target=events.clone();
        let mut t=Trace::new(Some("test".into()),RunLimits::default(),0,move|e:&RuntimeEvent|target.lock().unwrap().push(e.clone()));
        t.emit(EventKind::RunStarted,json!({}),Some(&json!({"secret":"x"})),true);
        t.fail(RunStatus::Denied,"first");
        t.fail(RunStatus::Timeout,"second");
        let report=t.finish(None);
        assert_eq!(report.status,RunStatus::Denied);
        assert_eq!(report.error.as_deref(),Some("first"));
        let events=events.lock().unwrap();
        assert_eq!(events[0].payload,None);
        assert!(events[0].payload_omitted);
        assert_eq!(events[1].kind,EventKind::RunFailed);
        assert_eq!(events[1].sequence,2);
        let mut t=Trace::new(None,RunLimits::default(),8,NoEvents);
        assert!(t.charge(1));
        assert!(bounded_json(&json!("12345678"),t.payload_bytes).is_err());
    }
    #[test]
    fn actual_wat_declared_lengths_and_rejections(){
        use crate::host_core::{State,mediate};
        use wasmtime::{Engine,Linker,Module,Store,StoreLimitsBuilder};

        #[derive(Clone)]
        struct Capture(Arc<Mutex<Vec<RuntimeEvent>>>);
        impl EventSink for Capture{
            fn on_event(&mut self,event:&RuntimeEvent){self.0.lock().unwrap().push(event.clone());}
        }
        struct Echo(usize);
        impl CommandHandler for Echo{
            fn call(&mut self,_:CommandRequest,_:CallContext)->Result<Value,HandlerError>{
                Ok(if self.0==0{json!({})}else{Value::String("x".repeat(self.0))})
            }
        }
        type TestState=State<HandlerPeer<Echo,Capture>,Boundary<Capture>>;
        let engine=Engine::default();
        let mut linker=Linker::<TestState>::new(&engine);
        linker.func_wrap("forge_stage","call",mediate::<HandlerPeer<Echo,Capture>,Boundary<Capture>>).unwrap();
        // Raw callback parameters, not CAD commands: name ptr/len, request ptr/len, output ptr/cap.
        let cases=[
            ("quota",(0,14,64,4097,8192,4096),false,0,Some("boundary_quota"),RunStatus::LimitExceeded,0,0),
            ("range",(0,14,65535,2,8192,4096),false,0,Some("boundary_range"),RunStatus::InvalidTransport,0,0),
            ("overlap",(0,14,8192,2,8192,4096),false,0,Some("boundary_range"),RunStatus::InvalidTransport,0,0),
            ("name-utf8",(32,1,64,2,8192,4096),false,0,Some("boundary_name"),RunStatus::InvalidTransport,0,0),
            ("json",(0,14,128,1,8192,4096),false,0,Some("request_json"),RunStatus::InvalidTransport,1,0),
            ("latched",(0,14,64,4097,8192,4096),true,0,Some("boundary_quota"),RunStatus::LimitExceeded,0,0),
            ("reply-capacity",(0,14,64,2,8192,4096),false,5000,Some("reply_capacity"),RunStatus::LimitExceeded,2,1),
            ("fresh",(0,14,64,2,8192,4096),false,0,None,RunStatus::Completed,2,1),
        ];
        for (name,args,repeat,reply_size,reason,status,charged,dispatched) in cases{
            let (n,nlen,p,len,out,cap)=args;
            let first=format!("i32.const {n} i32.const {nlen} i32.const {p} i32.const {len} i32.const {out} i32.const {cap} call $call");
            let program=if repeat{format!("{first} drop i32.const 0 i32.const 14 i32.const 64 i32.const 2 i32.const 8192 i32.const 4096 call $call")}else{first};
            let module=Module::new(&engine,format!(r#"(module
                (import "forge_stage" "call" (func $call (param i32 i32 i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1 1)
                (data (i32.const 0) "future.payload")
                (data (i32.const 32) "\ff")
                (data (i32.const 64) "{{}}")
                (data (i32.const 128) "{{")
                (func (export "run") (result i32) {program}))"#)).unwrap();
            let events=Capture(Arc::new(Mutex::new(Vec::new())));
            let trace=Arc::new(Mutex::new(Trace::new(Some(name.into()),RunLimits::default(),0,events.clone())));
            let policy=Boundary{trace:trace.clone(),failure:None,request_limit:4096,reply_limit:65536};
            let peer=HandlerPeer{handler:Echo(reply_size),trace:trace.clone(),reply_limit:65536};
            let mut store=Store::new(&engine,State::new(policy,peer,StoreLimitsBuilder::new().memory_size(65536).build()));
            store.limiter(|s|&mut s.limits);
            let instance=linker.instantiate(&mut store,&module).unwrap();
            let run=instance.get_typed_func::<(),i32>(&mut store,"run").unwrap();
            let result=run.call(&mut store,()).unwrap();
            let delivered=usize::from(status==RunStatus::Completed);
            assert_eq!(result,if delivered==1{2}else{-1},"{name}");
            assert_eq!(store.data().peer_calls,dispatched,"{name}");
            assert_eq!(store.data().delivered,delivered,"{name}");
            let memory=instance.get_memory(&mut store,"memory").unwrap();
            let bytes=&memory.data(&store)[8192..12288];
            if delivered==1{assert_eq!(&bytes[..2],b"{}");assert!(bytes[2..].iter().all(|b|*b==0));}
            else{assert!(bytes.iter().all(|b|*b==0),"{name}: rejection modified output");}
            let report=trace.lock().unwrap().finish(None);
            assert_eq!(report.status,status,"{name}");
            assert_eq!(report.metrics.request_bytes,charged,"{name}");
            assert_eq!(report.metrics.response_bytes,delivered*2,"{name}");
            assert_eq!(report.metrics.dispatched,dispatched,"{name}");
            assert_eq!(report.metrics.attempted,if repeat{2}else{1},"{name}");
            let observed=events.0.lock().unwrap();
            assert_eq!(observed[0].kind,EventKind::CommandAttempt);
            assert_eq!(observed[0].details,json!({
                "declared_name_bytes":nlen,"declared_request_bytes":len,
                "declared_reply_capacity_bytes":cap,"request_limit_bytes":4096}));
            let terminal=observed.iter().find(|e|e.call_id==Some(1)&&matches!(e.kind,
                EventKind::CommandError|EventKind::CommandResponse)).unwrap();
            assert_eq!(terminal.details["rejection"].as_str(),reason,"{name}");
            if repeat{
                let blocked=observed.iter().find(|e|e.call_id==Some(2)&&e.kind==EventKind::CommandError).unwrap();
                assert_eq!(blocked.details["rejection"],"prior_failure");
                assert_eq!(blocked.details["request_bytes"],0);
                assert_eq!(report.error.as_deref(),Some("Callback boundary rejected exchange"));
            }
            assert!(observed.iter().all(|e|e.payload.is_none()),"{name}");
        }
    }

    #[test]
    fn sink_panic_reported_without_reentering(){
        let mut t=Trace::new(None,RunLimits::default(),0,|_:&RuntimeEvent|panic!("test sink"));
        t.emit(EventKind::RunStarted,json!({}),None,true);
        let report=t.finish(None);
        assert!(report.sink_failed);
        assert_eq!(report.events_dropped,2);
    }
}

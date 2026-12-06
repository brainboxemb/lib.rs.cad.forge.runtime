//! Test-only current ABI limit reproduction; never connect to native CAD.
use forge_wasmtime_probe::{Runtime, RuntimeConfig, GuestIdentity, RunRequest, CommandHandler,
    CommandRequest, CallContext, HandlerError, RuntimeEvent, RunStatus, Value, InitError};
use std::{fs, path::PathBuf, sync::{Arc, Mutex}};

struct Echo {
    expected: Value,
    reply_bytes: usize,
    calls: Arc<Mutex<usize>>,
}
impl CommandHandler for Echo {
    fn call(&mut self, request: CommandRequest, _: CallContext) -> Result<Value, HandlerError> {
        *self.calls.lock().unwrap() += 1;
        if request.command != "future.payload" || request.params != self.expected {
            return Err(HandlerError::Failed("Unexpected generic payload".into()));
        }
        Ok(Value::from("x".repeat(self.reply_bytes - 2)))
    }
}

pub fn qualify(module: PathBuf, manifest: PathBuf, input: PathBuf, output: PathBuf) -> Result<(), String> {
    let identity: Value = fs::read_to_string(manifest).map_err(string)?.parse().map_err(string)?;
    let id = &identity["identity"];
    let guest = GuestIdentity {
        runtime_revision: field(id, "runtime_revision")?,
        forge_revision: field(id, "forge_revision")?,
        sha256: field(id, "sha256")?,
        abi: id["abi"].as_u64().ok_or("Missing ABI")?.try_into().map_err(string)?,
    };
    let data: Value = fs::read_to_string(input).map_err(string)?.parse().map_err(string)?;
    let bytes = fs::read(module).map_err(string)?;
    let mut runtime = Runtime::load_with_transport_limits(&bytes, RuntimeConfig::new(guest.clone()), forge_wasmtime_probe::TransportLimits{max_request_bytes:4096,max_reply_bytes:65536}).map_err(string)?;
    if runtime.info().max_request_bytes != 4096 || runtime.info().max_reply_bytes != 65536 {
        return Err("Not the v1 transport bounds under test".into());
    }
    let sized = |size: usize| format!("{{\"p\":\"{}\"}}", "x".repeat(size - 8));
    let mut cases = vec![
        ("request-at-limit".to_owned(), sized(4096), 2, RunStatus::GuestFailed, 1, 1),
        ("request-over-limit".to_owned(), sized(4097), 2, RunStatus::LimitExceeded, 0, 0),
        ("reply-at-limit".to_owned(), "{}".to_owned(), 65536, RunStatus::GuestFailed, 1, 1),
        ("reply-over-limit".to_owned(), "{}".to_owned(), 65537, RunStatus::LimitExceeded, 1, 0),
    ];
    for case in data["cases"].as_array().ok_or("Missing catalog cases")? {
        let raw = field(case, "raw")?;
        if raw.len() <= 4096 || case["wire_bytes"].as_u64() != Some(raw.len() as u64) {
            return Err("Catalog case does not exceed v1 input limit".into());
        }
        cases.push((field(case, "name")?, raw, 2, RunStatus::LimitExceeded, 0, 0));
    }
    let rows = run_cases(&mut runtime, cases)?;
    // Prove the existing/default path independently before exercising the candidate.
    for bad in [0,4095,262145,usize::MAX] {
        if !matches!(Runtime::load_with_transport_limits(&bytes,RuntimeConfig::new(guest.clone()),forge_wasmtime_probe::TransportLimits{max_request_bytes:bad,max_reply_bytes:65536}),Err(InitError::Configuration)) {
            return Err(format!("Invalid request limit accepted: {bad}"));
        }
    }
    let mut opt_in = Runtime::load_with_transport_limits(&bytes,RuntimeConfig::new(guest.clone()),forge_wasmtime_probe::TransportLimits{max_request_bytes:16384,max_reply_bytes:65536}).map_err(string)?;
    if opt_in.info().max_request_bytes != 16384 || opt_in.info().max_reply_bytes != 65536
        || runtime.info().max_request_bytes != 4096 {
        return Err("Unexpected opt-in/default limits".into());
    }
    let mut opt_cases = vec![
        ("opt-request-4097".to_owned(), sized(4097), 2, RunStatus::GuestFailed, 1, 1),
        ("opt-request-16384".to_owned(), sized(16384), 2, RunStatus::GuestFailed, 1, 1),
        ("opt-request-16385".to_owned(), sized(16385), 2, RunStatus::LimitExceeded, 0, 0),
        ("opt-reply-65536".to_owned(), "{}".to_owned(), 65536, RunStatus::GuestFailed, 1, 1),
        ("opt-reply-65537".to_owned(), "{}".to_owned(), 65537, RunStatus::LimitExceeded, 1, 0),
        ("opt-duplicate-key".to_owned(), format!("{{\"p\":\"{}\",\"p\":1}}", "x".repeat(5000)), 2, RunStatus::InvalidTransport, 0, 0),
        ("opt-json-depth".to_owned(), format!("{{\"p\":{}\"{}\"{}}}", "[".repeat(40), "x".repeat(5000), "]".repeat(40)), 2, RunStatus::InvalidTransport, 0, 0),
    ];
    for case in data["cases"].as_array().ok_or("Missing catalog cases")? {
        opt_cases.push((format!("opt-{}",field(case,"name")?),field(case,"raw")?,2,RunStatus::GuestFailed,1,1));
    }
    let mut opt_rows=run_cases(&mut opt_in,opt_cases)?;
    let probe=opt_in.probe(|_: &RuntimeEvent| {});
    let opt_recovered=probe.denial_observed && probe.python_forge_roundtrip && probe.recovery_observed;
    let mut config=RuntimeConfig::new(guest.clone());
    config.limits.max_exchange_bytes=4096;
    let mut aggregate=Runtime::load_with_transport_limits(&bytes,config,forge_wasmtime_probe::TransportLimits{max_request_bytes:16384,max_reply_bytes:65536}).map_err(string)?;
    opt_rows.extend(run_cases(&mut aggregate,vec![("opt-aggregate".into(),sized(4097),2,RunStatus::LimitExceeded,0,0)])?);
    let probe=runtime.probe(|_: &RuntimeEvent| {});
    let recovered=probe.denial_observed && probe.python_forge_roundtrip && probe.recovery_observed;
    let document=object([
        ("scope", Value::from("generic callback only; no CAD")),
        ("runtime_revision", Value::from(guest.runtime_revision)), ("forge_revision", Value::from(guest.forge_revision)),
        ("guest_sha256", Value::from(guest.sha256)), ("probe_recovery", Value::from(recovered)),
        ("request_limit", Value::from(4096)), ("reply_limit", Value::from(65536)),
        ("cases", Value::Array(rows)),
        ("opt_in", object([("request_limit",Value::from(16384)),("probe_recovery",Value::from(opt_recovered)),("cases",Value::Array(opt_rows))])),
    ]);
    fs::write(output,document.to_string()).map_err(string)?;
    if !recovered || !opt_recovered { return Err("Probe recovery failed".into()); }
    Ok(())
}

type Case=(String,String,usize,RunStatus,usize,usize);
fn run_cases(runtime:&mut Runtime,cases:Vec<Case>)->Result<Vec<Value>,String>{
    let mut rows=Vec::new();
    for (name, raw, reply_bytes, status, dispatched, delivered) in cases {
        let expected = raw.parse::<Value>().map_err(string)?;
        // JSON string literal is also a Python string literal for these ASCII records.
        // Explicit final exception is the same diagnostic-marker technique as Runtime::probe.
        let source = format!("import cbpf\nimport json\nfrom _forge_host import call\nassert len(json.loads(call('future.payload', {}))) == {}\nraise RuntimeError('PAYLOAD_PROBE_COMPLETE')\n",
            Value::from(raw.as_str()), reply_bytes - 2);
        let calls = Arc::new(Mutex::new(0));
        let events = Arc::new(Mutex::new(Vec::new()));
        let target = events.clone();
        let report = runtime.run(RunRequest { source: &source, correlation_id: Some(&name) },
            Echo { expected, reply_bytes, calls: calls.clone() },
            move |e: &RuntimeEvent| target.lock().unwrap().push(e.to_json()));
        let calls = *calls.lock().unwrap();
        if report.status != status || report.metrics.attempted != 1 || report.metrics.dispatched != dispatched
            || report.metrics.delivered != delivered || calls != dispatched || report.events_dropped != 0
            || report.sink_failed || (delivered == 1 && !report.guest.as_ref().is_some_and(|v|
                v.to_string().contains("PAYLOAD_PROBE_COMPLETE"))) {
            return Err(format!("Unexpected boundary result {name}: {report:?}"));
        }
        let row = object([
            ("name", Value::from(name.as_str())), ("wire_request_bytes", Value::from(raw.len())),
            ("planned_reply_bytes", Value::from(reply_bytes)), ("status", Value::from(report.status.as_str())),
            ("attempted", Value::from(report.metrics.attempted)), ("dispatched", Value::from(report.metrics.dispatched)),
            ("delivered", Value::from(report.metrics.delivered)), ("handler_calls", Value::from(calls)),
            ("request_bytes", Value::from(report.metrics.request_bytes)),
            ("response_bytes", Value::from(report.metrics.response_bytes)),
            ("events", Value::Array(events.lock().unwrap().clone())),
        ]);
        println!("Payload {}: {}", name, row);
        rows.push(row);
    }
    Ok(rows)
}

fn object<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::Object(entries.into_iter().map(|(key,value)| (key.to_owned(),value)).collect())
}
fn field(value: &Value, key: &str) -> Result<String, String> {
    value[key].as_str().map(str::to_owned).ok_or_else(|| format!("Missing {key}"))
}
fn string(error: impl std::fmt::Display) -> String { error.to_string() }

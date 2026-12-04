//! Test-only replay of upstream Forge connector records through the public host.
use forge_wasmtime_probe::{Runtime, RuntimeConfig, GuestIdentity, RunRequest, CommandHandler,
    CommandRequest, CallContext, HandlerError, RuntimeEvent, EventKind, RunStatus, Value};
use std::{fs, path::PathBuf, sync::{Arc, Mutex}};

#[derive(Default)]
struct State {
    matched: usize,
    reason: Option<String>,
}
struct Replay {
    calls: Vec<Value>,
    state: Arc<Mutex<State>>,
}
impl CommandHandler for Replay {
    fn call(&mut self, request: CommandRequest, _: CallContext) -> Result<Value, HandlerError> {
        let mut state = self.state.lock().unwrap();
        let reply = self.calls.get(state.matched).and_then(|expected| {
            if expected["command"].as_str() == Some(request.command.as_str())
                && equivalent(&expected["params"], &request.params) {
                Some(expected["reply"].clone())
            } else {
                None
            }
        });
        if let Some(reply) = reply {
            state.matched += 1;
            return Ok(reply);
        }
        let reason = if state.matched == self.calls.len() && request.command == "inspect.measure" {
            "missing recorded final measurement".to_owned()
        } else {
            format!("unmatched command {} at recorded index {}", request.command, state.matched)
        };
        state.reason = Some(reason.clone());
        Err(HandlerError::Denied(reason))
    }
}

pub fn qualify(module: PathBuf, manifest: PathBuf, fixtures: PathBuf, output: PathBuf) -> Result<(), String> {
    let identity: Value = fs::read_to_string(manifest).map_err(string)?.parse().map_err(string)?;
    let id = &identity["identity"];
    let guest = GuestIdentity {
        runtime_revision: field(id, "runtime_revision")?,
        forge_revision: field(id, "forge_revision")?,
        sha256: field(id, "sha256")?,
        abi: id["abi"].as_u64().ok_or("Missing ABI")?.try_into().map_err(string)?,
    };
    let fixture: Value = fs::read_to_string(fixtures).map_err(string)?.parse().map_err(string)?;
    if fixture["forge_revision"].as_str() != Some(guest.forge_revision.as_str()) {
        return Err("Replay Forge revision differs from guest".into());
    }
    let bytes = fs::read(module).map_err(string)?;
    let mut runtime = Runtime::load(&bytes, RuntimeConfig::new(guest.clone())).map_err(string)?;
    let info = runtime.info();
    let limits = object([
        ("timeout_us", Value::from(info.limits.timeout.as_micros() as u64)),
        ("max_calls", Value::from(info.limits.max_calls)),
        ("max_exchange_bytes", Value::from(info.limits.max_exchange_bytes)),
        ("max_json_depth", Value::from(info.limits.max_json_depth)),
        ("max_source_bytes", Value::from(info.max_source_bytes)),
        ("max_result_bytes", Value::from(info.max_result_bytes)),
        ("max_request_bytes", Value::from(info.max_request_bytes)),
        ("max_reply_bytes", Value::from(info.max_reply_bytes)),
        ("max_command_name_bytes", Value::from(info.max_command_name_bytes)),
        ("memory_limit_bytes", Value::from(info.memory_limit_bytes)),
        ("fuel_limit", Value::from(info.fuel_limit)),
    ]);
    let load_us = info.load_duration.as_micros() as u64;
    let cases = fixture["cases"].as_array().ok_or("Missing replay cases")?;
    let first = cases.first().ok_or("Empty replay cases")?;
    let negative = verify_mismatch(&mut runtime, first)?;
    let mut rows = Vec::new();
    for case in cases {
        let name = field(case, "name")?;
        let source = field(case, "source")?;
        let calls = case["calls"].as_array().ok_or("Missing calls")?.clone();
        let expected = calls.len();
        let state = Arc::new(Mutex::new(State::default()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let target = events.clone();
        let report = runtime.run(RunRequest { source: &source, correlation_id: Some(&name) },
            Replay { calls, state: state.clone() },
            move |event: &RuntimeEvent| target.lock().unwrap().push(event.clone()));
        let state = state.lock().unwrap();
        let events = events.lock().unwrap();
        let complete_prefix = state.matched == expected && report.metrics.delivered == expected;
        let outcome = if complete_prefix && report.status == RunStatus::Denied
            && state.reason.as_deref() == Some("missing recorded final measurement") {
            "recorded_prefix_complete"
        } else if complete_prefix && report.completed() {
            "recorded_sequence_complete"
        } else {
            "incomplete"
        };
        // Terminal run totals are not individual message sizes.
        let request_max = events.iter().filter(|e| e.call_id.is_some())
            .filter_map(|e| e.details["request_bytes"].as_u64()).max().unwrap_or(0);
        let reply_max = events.iter().filter(|e| e.call_id.is_some())
            .filter_map(|e| e.details["response_bytes"].as_u64()).max().unwrap_or(0);
        let names_bytes: usize = events.iter().filter(|e| e.kind == EventKind::CommandRequest)
            .filter_map(|e| e.command.as_ref()).map(|s| s.len()).sum();
        if events.first().map(|e| e.kind) != Some(EventKind::RunStarted)
            || events.last().map(|e| e.kind) != Some(if report.completed() { EventKind::RunCompleted } else { EventKind::RunFailed })
            || events.len() as u64 != report.last_event_sequence || report.events_dropped != 0 || report.sink_failed
            || events.iter().enumerate().any(|(i,e)| e.sequence != i as u64 + 1
                || e.run_id != report.run_id || e.correlation_id.as_deref() != Some(name.as_str()) || e.payload.is_some()) {
            return Err(format!("Incomplete replay event stream: {name}"));
        }
        let row = object([
            ("name", Value::from(name.as_str())), ("source_blob", case["source_blob"].clone()),
            ("fixture_blob", case["fixture_blob"].clone()), ("source_bytes", Value::from(source.len())),
            ("expected_calls", Value::from(expected)), ("matched", Value::from(state.matched)),
            ("outcome", Value::from(outcome)), ("status", Value::from(report.status.as_str())),
            ("replay_reason", Value::from(state.reason.clone())), ("error", Value::from(report.error.clone())),
            ("attempted", Value::from(report.metrics.attempted)), ("dispatched", Value::from(report.metrics.dispatched)),
            ("delivered", Value::from(report.metrics.delivered)), ("request_bytes", Value::from(report.metrics.request_bytes)),
            ("response_bytes", Value::from(report.metrics.response_bytes)),
            ("max_observed_request_bytes", Value::from(request_max)), ("max_observed_reply_bytes", Value::from(reply_max)),
            ("decoded_command_name_bytes", Value::from(names_bytes)),
            ("observed_exchange_bytes", Value::from(names_bytes + report.metrics.request_bytes + report.metrics.response_bytes)),
            ("elapsed_us", Value::from(report.duration.as_micros() as u64)),
            ("handler_us", Value::from(report.metrics.handler_time.as_micros() as u64)),
            ("fuel_used", report.metrics.fuel_used.map(Value::from).unwrap_or(Value::Null)),
            ("final_memory_bytes", report.metrics.final_memory_bytes.map(Value::from).unwrap_or(Value::Null)),
            ("events", Value::Array(events.iter().map(RuntimeEvent::to_json).collect())),
        ]);
        println!("Replay {}: {}", name, row);
        rows.push(row);
    }
    let probe = runtime.probe(|_: &RuntimeEvent| {});
    let recovered = probe.denial_observed && probe.python_forge_roundtrip && probe.recovery_observed;
    let document = object([
        ("scope", Value::from("synthetic recorded construction only; no CAD geometry")),
        ("runtime_revision", Value::from(guest.runtime_revision)), ("forge_revision", Value::from(guest.forge_revision)),
        ("guest_sha256", Value::from(guest.sha256)), ("probe_recovery", Value::from(recovered)),
        ("cases", Value::Array(rows)), ("negative", negative), ("limits", limits),
        ("load_us", Value::from(load_us)), ("event_payload_bytes", Value::from(0)),
    ]);
    fs::write(output, document.to_string()).map_err(string)?;
    if !recovered || !document["cases"].as_array().unwrap().iter().any(|row|
        row["outcome"] == "recorded_prefix_complete" || row["outcome"] == "recorded_sequence_complete") {
        return Err("No recorded construction completed or recovery failed".into());
    }
    Ok(())
}

fn verify_mismatch(runtime: &mut Runtime, case: &Value) -> Result<Value, String> {
    let source = field(case, "source")?;
    let original = case["calls"].as_array().ok_or("Missing negative fixture")?;
    if original.is_empty() { return Err("Empty negative fixture".into()); }
    let mut results = Vec::new();
    for change in ["command", "params"] {
        let mut calls = original.clone();
        calls[0][change] = if change == "command" { Value::from("future.mismatch") }
            else { object([("unexpected", Value::Bool(true))]) };
        let state = Arc::new(Mutex::new(State::default()));
        let report = runtime.run(RunRequest { source: &source, correlation_id: Some(change) },
            Replay { calls, state: state.clone() }, |_: &RuntimeEvent| {});
        let state = state.lock().unwrap();
        if report.status != RunStatus::Denied || state.matched != 0 || report.metrics.delivered != 0
            || report.metrics.dispatched != 1
            || !state.reason.as_deref().is_some_and(|s| s.starts_with("unmatched command")) {
            return Err(format!("Mismatch was not rejected: {change}: {report:?}"));
        }
        results.push(object([("change", Value::from(change)), ("status", Value::from(report.status.as_str())),
            ("matched", Value::from(state.matched)), ("delivered", Value::from(report.metrics.delivered))]));
    }
    Ok(Value::Array(results))
}

fn equivalent(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x == y || x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len()
            && x.iter().zip(y).all(|(a,b)| equivalent(a,b)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len()
            && x.iter().all(|(k,a)| y.get(k).is_some_and(|b| equivalent(a,b))),
        _ => a == b,
    }
}
fn object<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::Object(entries.into_iter().map(|(key,value)| (key.to_owned(),value)).collect())
}
fn field(value: &Value, key: &str) -> Result<String, String> {
    value[key].as_str().map(str::to_owned).ok_or_else(|| format!("Missing {key}"))
}
fn string(error: impl std::fmt::Display) -> String { error.to_string() }

# Consumer API contract — ABI 3 and unified ABI 4 candidate

Approved direction 2026-12-04, #73; maintainer decision 2026-12-06: ABI 3 is the existing qualified consumer execution ABI (Change 0079). Change 0084 adds the explicit ABI 4 candidate for unified validation and execution; old immutable consumer pins retain ABI 3. Historical release revisions retain their own guest. This branch is not yet a qualified production release. This document leads the implementation. Implemented and independently qualified in PR #118, integrated on dev and promoted to main in #119. Stable promotion and exact revision/guest qualification status are recorded in Change 0064. The supported deliverable is a normal Rust Cargo dependency and a matching trusted source-execution WASM guest. No worker process, separate CAD library, or shape-specific runtime API is required. The exact guest hash, ABI, runtime revision and frozen Forge revision are qualified together. Do not load arbitrary guest modules as trusted product guests.

## Responsibility

| Runtime | Consumer | Forge / CAD tool |
| --- | --- | --- |
| Load and validate guest ABI; isolated fresh execution; generic bounded JSON transport; deadlines/fuel/memory; diagnostics and event reporting | Supply trusted command handler; authorize every operation; private document/session; enforce native I/O deadline; rollback and publication; durable logs | Forge owns model semantics and backend translation; CAD tool validates commands and computes geometry |

Runtime never recognizes individual CAD commands or copies native command schemas. Unknown names can pass transport checks; only the consumer decides whether they may execute. Failure cannot authorize publication. A successful report means isolated execution completed, not CAD publication.

## Public operations

The following is the public Rust facade. Existing package name is retained for Cargo compatibility. Enable only `execution` (not `staged-abi`) for regular execution. The latter is a temporary compatibility feature. Use an immutable qualified Git revision, not a moving branch.

```rust
let mut runtime = Runtime::load(guest_bytes, config)?;
let info = runtime.info();
let report = runtime.run(RunRequest { source, correlation_id: Some(request_id) }, handler, events);
if !report.completed() { /* consumer discards private CAD stage */ }
```

- Runtime::load: verify imports/exports, limits and trusted guest identity, compile once. Return InitError::Configuration, GuestIdentity or Module. Verify SHA-256, ABI and frozen Forge revision against a trusted artifact manifest; the manifest's runtime Git revision is checked by the distribution/consumer qualification, not inferred from a hash. Module preparation has its own measured duration; execution deadline starts per run.
- Runtime::info: runtime version, ABI, effective limits, paired guest/Forge identity and load timing. Do not pretend unverified identity is observed.
- Runtime::run: serial synchronous execution, fresh store, input UTF-8 source, caller correlation ID; unique host run ID, host-provided trusted command handler and event sink. Owned Send + 'static handler/sink enter the store. Consumers can use shared handles to retain session or log state. The caller runs on a worker thread with the qualified 32 MiB native stack; no new process or background job is hidden. Every started run returns a report, including rejected input, traps, callback errors and timeout; no native fallback.
- Runtime::probe: independent diagnostic entry point for ABI, Python/Forge execution, callback roundtrip and recovery; report each observed result and duration. The probe calls runtime.probe from actual frozen Python/Forge source, verifies a consumer denial followed by a fresh echo roundtrip. The echo source deliberately raises a final diagnostic marker to avoid creating a CAD model; the ProbeReport is the success indicator, not the probe run's GuestFailed status. No actual CAD connection required.
- CommandHandler::call: receive exact command name, JSON object, host run/call identity and remaining deadline; return JSON value or explicit denial/transport failure/timeout. Native CAD error responses may be returned as ordinary protocol values where the existing Forge backend expects them. Handler is trusted and must bound both request and response transport; a Wasmtime epoch cannot interrupt a blocking native callback. No automatic retry.
- EventSink: ordered host events with bounded data, see [observability](observability.md). Consumer chooses destination and retention. Logging does not confer authority.

## Input and output

RunRequest contains source and optional caller correlation ID. Guest currently selects existing Forge SolidCraft backend internally; expose only actually supported guest modes. Backend selection is a future guest capability, never a Rust CAD command registry. RunReport contains status, run ID, duration, callback counters, measured fuel, bounded guest result/diagnostic, and last event sequence. Distinguish invalid source, guest trap/failure, limit, handler denial/failure and timeout; preserve first failure even when guest catches an error. No CAD-specific success criteria in Rust.

Transport validates memory ranges, disjoint buffers, UTF-8, command token syntax, strict JSON (reject duplicate decoded keys), bounded size/depth and aggregate traffic/calls. Params must be an object; replies may be any valid JSON value. Preserve names and semantic JSON values without rewriting CAD fields. Current candidate ABI 3 retains the negotiated transport: 64-byte command name; default 262144-byte request and 4194304-byte JSON reply; 64 KiB aggregate project source; 512 KiB canonical project wire; 2 MiB result; 256 MiB linear memory; 10^10 fuel; 15 s run. Default limits: 1024 callback attempts, 16 MiB aggregate exchange, JSON depth 32. Configurable run limits must be positive and within ceilings (15 s, 4096 attempts, 64 MiB exchange, depth 64). Explicit transport sizes are selected by `Runtime::load_with_transport_limits` (request 4096..=262144, reply 65536..=4194304). No separate legacy request-size API or old product ABI fallback. Historical Changes 0067 and 0069 document the earlier releases.

## Project execution and validation (Change 0079)

`Runtime::run` still takes a single source. `Runtime::run_project(ProjectRunRequest { project, correlation_id }, handler, events)` takes the same typed `project_source::ProjectSource` as `SourceValidator::check_project_syntax` and `evaluate_project_ir`. The project contains one logical entry and at most 64 named module/package/namespace records. Its canonical hash, aggregate size and module count identify the exact immutable input. The host preprocessor collects only authorized source dependencies before the sandbox runs; the sandbox finds imports in the supplied in-memory records, never the ambient host filesystem. The preprocessor and the three exact catalog closures are qualified on both platforms in Changes 0078–0080, promoted through #173. Actual Remote CAD acceptance is separate. For ABI 3 validation remains a separate zero-import guest family. ABI 4 adds separate syntax and IR entry points to the execution guest, with no change to typed project input.

Change 0081 adds `validate_project(&mut SourceValidator, ValidationMode, &ProjectSource)` to the existing bounded diagnostic service. The ordinary `validate_source` and project entry share the same pipeline and result schema. The packaged validation worker uses a project-capable zero-import guest; its private serial request has exactly `request_id`, `mode`, and either `source` or `project` (the canonical UTF-8 manifest string). The existing source and output quotas are unchanged. The project envelope is bounded at twice the canonical wire ceiling plus 4096 bytes; the decoded manifest retains its existing 64 KiB aggregate source and 512 KiB wire limits. Known helper logical filenames may appear in diagnostic text; helper coordinates never navigate the entry document. No CAD callback, filesystem lookup or execution grant. The existing worker and SourceValidator remain compatibility routes. ABI 4 uses the same diagnostic projection without a separate validator process or second guest.

These inline JSON limits are not a full-image resolution limit. A complete image or export needed by the host/UI/Assistant can remain in consumer-owned binary storage, with only scoped reference, MIME, length and integrity metadata in JSON. Do not copy native CAD schemas into Runtime or grant filesystem/render access. Native RPC frame bounds, authorization, file integrity, artifact delivery and lifetime are consumer-owned. See [Change 0069](changes/0069-large-payload.md).

## Unified validation (Change 0084)

```rust
let mut runtime = Runtime::load(unified_guest_bytes, config)?; // guest.abi = UNIFIED_ABI
let diagnostic = runtime.validate_source(ValidationMode::Model, source);
// The same Runtime also accepts validate_project(mode, &project).
// Execution still requires an explicitly supplied trusted CommandHandler.
```

Validation returns the existing sanitized JSON status and diagnostic contract. No caller-supplied CAD handler or file grant is accepted. Syntax compiles only; model validation uses the isolated IR entry, with no registered _forge_host Python module, no transport negotiation and a sticky deny-only host import. Any attempted callback makes validation unavailable even if guest code catches the error. Both routes use fresh stores and exclusive mutable Runtime ownership to serialize engine epochs; no native Python fallback. The validation path retains its existing fixed resource ceilings. ABI 3 returns unavailable for these new Runtime validation methods, never falls back to native. Existing SourceValidator rejects any import, including ABI 4. In-process native abort/OOM is not independently contained.

Build the explicit candidate with `python modules/ci/run.py --profile unified-runtime-platform`: `build/forge_unified.wasm` plus `build/unified-guest.json`, schema 1, ABI 4. Linux/Windows focused qualification passed in 47883586987; the retained legacy regression and exact permanent-lane consumer pin are still required. Do not relabel an ABI 3 artifact or infer distribution rights.

## Acceptance

Independent Cargo consumer uses only public facade and exact guest pair, on Linux and Windows. An arbitrary command not known to Runtime roundtrips unchanged, consumer denial and timeout are observable, malformed transport is rejected before dispatch, fresh execution recovers. No schema mirror or geometry imports in regular public API. Actual Forge guest path exercised in addition to generic transport probe. Independent sandbox and transport negative tests remain; obsolete product ABI builds are not required. Promote accepted foundation before further optional features; real CAD session/rollback/reopen qualification belongs to Remote/plugin. No production or release approval.

## Exact public signatures and result contract

```rust
pub trait CommandHandler: Send + 'static {
    fn call(&mut self, request: CommandRequest, context: CallContext)
        -> Result<Value, HandlerError>;
}
pub trait EventSink: Send + 'static {
    fn on_event(&mut self, event: &RuntimeEvent);
}
```

Runtime::load takes &[u8] and RuntimeConfig, returning Result<Runtime, InitError>. RuntimeConfig::new takes GuestIdentity (runtime_revision, forge_revision, sha256, abi). Runtime::info returns &RuntimeInfo. Runtime::run takes &mut self, RunRequest<'_> (source: &str, correlation_id: Option<&str>, max 128 bytes), owned CommandHandler and owned EventSink, returning RunReport without an outer Result. Runtime::probe takes &mut self and an owned EventSink, returning ProbeReport. Value is re-exported serde_json::Value. NoEvents or a Send + 'static FnMut(&RuntimeEvent) can be supplied as sink.

CommandRequest owns the exact command String and params Value. CallContext contains run_id, correlation_id, call_id and monotonic deadline Instant; remaining() computes remaining Duration. HandlerError has Denied(String), Failed(String), Timeout. The handler may return a native protocol error object as ordinary JSON when expected by Forge; it must never mistake an untrusted guest request for authorization. Runtime reports the first host/transport failure even if caught by Python. Handler panic is reported as failure; blocking native I/O cannot be forcibly interrupted by an epoch.

RunStatus: Completed, InvalidRequest, InvalidTransport, LimitExceeded, Denied, HandlerFailed, Timeout, GuestFailed, GuestTrap, InternalError. RunReport contains duration, metrics, optional bounded guest JSON/error, last_event_sequence, events_dropped, sink_failed, run_id and correlation_id. completed() checks the host status, not publication permission. Metrics include attempted/dispatched/delivered/failed, request/reply bytes, handler time, optional consumed fuel and final observed linear memory (not peak RSS). Guest result contains buffered output and diagnostics when available.

RuntimeInfo reports package version, guest manifest identity, effective configurable and fixed limits, and load_duration. The existing execution ABI is PROJECT_ABI=3; the explicit candidate UNIFIED_ABI=4 is separately validated against its exact import/export inventory. The packaging action builds forge_execution.wasm with execution-guest.json (schema 1, exact guest hash, frozen Forge and checkout revision, lock hash). The trusted consumer must verify provenance and use the exact qualified host/guest pair. The existing zero-import validation guest is a different ABI; passing it to Runtime::load is not supported. Use SourceValidator for that mode.

See [working independent consumer](../examples/git_consumer/execution.rs) for actual usage and [observability](observability.md) for event details. No bundled release or production CAD authorization.

## Consumer build and exact pairing

The transitional Cargo package name is `forge-wasmtime-probe` (Rust import `forge_wasmtime_probe`). Depend on the accepted immutable revision, not a branch or the legacy staging feature:

```toml
[dependencies]
forge-wasmtime-probe = { git = "https://github.com/brainboxemb/lib.rs.cad.forge.runtime.git", rev = "<qualified-full-runtime-revision>", default-features = false, features = ["execution"] }
```

Current independently qualified source baseline: `24351490284465c5debe08dcd7ea4c0eaf1f14c3` (#132, Change 0067); exact final-revision guest/consumer/payload qualification [47389575738](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47389575738) passed Linux and Windows. Previous `158663d2` pin remains valid for existing integrations. The two build-platform guest hashes differ; use each actual trusted paired manifest and guest, not an assumed byte-identical cross-platform build. See Changes 0064 and 0067 for evidence. In a trusted checkout of the selected exact revision, install the prerequisites from the [developer manual](developer_manual.md) and build the execution guest using the existing controller:

```sh
python modules/ci/run.py --profile fast --action execution-guest-build
```

The resulting `build/forge_execution.wasm` and `build/execution-guest.json` are the ABI 3 pair. Use the exact matching manifest and host revision; no automatic conversion or relabeling. The manifest contains the actual checkout revision, frozen Forge revision, guest SHA-256, ABI and lock SHA-256. A PR's CI checkout can be a synthetic merge commit: never relabel its manifest with the final squash or main commit merely because the source tree is identical. Build and independently qualify the exact selected permanent-lane checkout (`python modules/ci/run.py --profile git-consumer-platform`, on Linux and Windows, or CI profile `git-consumer`). Inspect the actual `build/git-consumer.json` and `build/execution-consumer.json` evidence. The first is a local Git dependency smoke gate, not a production distribution or actual CAD acceptance. The consumer must audit its own resolved lock, artifact provenance and actual native transaction path before migration; no consumer pin is implicitly approved by a source merge.

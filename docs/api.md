# Consumer API contract — version 1 (implementation target)

Approved direction 2026-12-04, #73. This document leads the implementation; it is not evidence that these functions already exist. The supported deliverable is a normal Rust Cargo dependency and a matching trusted source-execution WASM guest. No worker process, separate CAD library, or shape-specific runtime API is required. The exact guest hash, ABI, runtime revision and frozen Forge revision are qualified together. Do not load arbitrary guest modules as trusted product guests.

## Responsibility

| Runtime | Consumer | Forge / CAD tool |
| --- | --- | --- |
| Load and validate guest ABI; isolated fresh execution; generic bounded JSON transport; deadlines/fuel/memory; diagnostics and event reporting | Supply trusted command handler; authorize every operation; private document/session; enforce native I/O deadline; rollback and publication; durable logs | Forge owns model semantics and backend translation; CAD tool validates commands and computes geometry |

Runtime never recognizes individual CAD commands or copies native command schemas. Unknown names can pass transport checks; only the consumer decides whether they may execute. Failure cannot authorize publication. A successful report means isolated execution completed, not CAD publication.

## Public operations

The following conceptual Rust facade is the contract. Exact ownership signatures can be adjusted to fit Wasmtime's store lifetime without new CAD abstractions; document and qualify the actual signatures before consumer handoff.

```rust
let mut runtime = Runtime::load(guest_bytes, config)?;
let info = runtime.info();
let report = runtime.run(request, handler, events);
```

- Runtime::load: verify imports/exports, limits and trusted guest identity, compile once. Return typed initialization error. Module preparation has its own measured duration; execution deadline starts per run.
- Runtime::info: runtime version, ABI, effective limits, paired guest/Forge identity and load timing. Do not pretend unverified identity is observed.
- Runtime::run: serial synchronous execution, fresh store, input UTF-8 source, caller correlation ID; unique host run ID, host-provided trusted command handler and event sink. An owned handler/sink or shared consumer handles may be necessary for the store; do not hide a process or background runtime. Every started run returns a report, including rejected input, traps, callback errors and timeout; no native fallback.
- Runtime::probe: independent diagnostic entry point for ABI, Python/Forge execution, callback roundtrip and recovery; report each observed result and duration. No actual CAD connection required for the transport probe.
- CommandHandler::call: receive exact command name, JSON object, host run/call identity and remaining deadline; return JSON value or explicit denial/transport failure/timeout. Native CAD error responses may be returned as ordinary protocol values where the existing Forge backend expects them. Handler is trusted and must bound both request and response transport; a Wasmtime epoch cannot interrupt a blocking native callback. No automatic retry.
- EventSink: ordered host events with bounded data, see [observability](observability.md). Consumer chooses destination and retention. Logging does not confer authority.

## Input and output

RunRequest contains source and optional caller correlation ID. Guest currently selects existing Forge SolidCraft backend internally; expose only actually supported guest modes. Backend selection is a future guest capability, never a Rust CAD command registry. RunReport contains status, run ID, duration, callback counters, measured fuel, bounded guest result/diagnostic, and last event sequence. Distinguish invalid source, guest trap/failure, limit, handler denial/failure and timeout; preserve first failure even when guest catches an error. No CAD-specific success criteria in Rust.

Transport validates memory ranges, disjoint buffers, UTF-8, command token syntax, strict JSON (reject duplicate decoded keys), bounded size/depth and aggregate traffic/calls. Params must be an object; replies may be any valid JSON value. Preserve names and semantic JSON values without rewriting CAD fields. Existing ABI ceiling: 64-byte command name, 4096-byte input, 65536-byte output, 64 KiB source, 2 MiB result, 256 MiB linear memory, 10^10 fuel and 15 s run. These are starting bounds, not a feature quota. Configurable run limits must be positive and within qualified ceilings. Document actual limits; widen only through explicit ABI/guest qualification, not per CAD feature.

## Acceptance

Independent Cargo consumer uses only public facade and exact guest pair, on Linux and Windows. An arbitrary command not known to Runtime roundtrips unchanged, consumer denial and timeout are observable, malformed transport is rejected before dispatch, fresh execution recovers. No schema mirror or geometry imports in regular public API. Actual Forge guest path exercised in addition to generic transport probe. Existing legacy tests retained until migration. Promote accepted foundation before further optional features; real CAD session/rollback/reopen qualification belongs to Remote/plugin. No production or release approval.

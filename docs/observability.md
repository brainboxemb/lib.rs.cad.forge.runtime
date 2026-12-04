# Observability contract — version 1

Implemented contract for Change 0064 / PR #118, promoted to main in #119. Host events describe what the runtime actually observes. They are not agent reasoning or claims about external operations. Remote correlates its agent/tool events using its supplied request ID.

## Event envelope

Every event has run_id, optional correlation_id, monotonically increasing sequence starting at 1 per run, monotonic elapsed time, kind and bounded structured details. Callback events carry call_id (attempt ordinal), exact command token if decoded, request/response byte count, duration and outcome. Metadata only by default. Payload capture opt-in via RuntimeConfig.event_payload_bytes (0 default, maximum 65536); runtime omits over-budget payloads and sets payload_omitted rather than silently truncating. Consumer must redact before persistence. The sink is synchronous, trusted, must not block or reenter; runtime cannot interrupt a blocking sink. Sink panic is caught, subsequent event delivery is suppressed and sink_failed/events_dropped are reported; CAD authorization does not change. Consumer owns file paths, format, flushing and retention. No filesystem side effects from the library itself.

## Events

| Kind | Timing / data |
| --- | --- |
| runtime initialization | Load outcome and compile duration, via info/init error or consumer log |
| run.started | Before source validation/execution, source bytes and correlation |
| run.phase | Guest instantiation/execution/result extraction where measured |
| command.attempt | Before decoding each ABI call, including malformed inputs; untrusted declared lengths and effective request limit |
| command.request | Before trusted handler dispatch, name/bytes/id |
| command.response | After response accepted and delivered, duration/bytes |
| command.denied / command.error / command.timeout | Terminal event for failed attempted call; first failure latched |
| guest.log / guest.diagnostic | Bounded guest-provided data marked as such, not host authority |
| run.completed / run.failed | Exactly one terminal event for every returned run, metrics/status |

Current guest captures stdout/stderr into one bounded BuildLog (16384 characters), delivered with final result. Do not claim streaming Python stdout/stderr or separate streams until guest ABI support is qualified. Host callback events must be live. A crash or process kill may prevent final event; the consumer can persist prior events to identify last observed action. Report partial metrics on normal error paths. No promise of durable logs without a consumer sink.

## Probes and metrics

Probe results distinguish actual observed checks from unsupported/not run. Public diagnostics cover guest ABI/load, Python/Forge, arbitrary callback roundtrip and recovery. No CAD feature implementation in probes. Consumer tests real backend reachability and transaction behavior. Report actual elapsed time, callback counts (attempted, dispatched, delivered, failed), request/reply bytes, fuel consumed if available, and initialization duration separately. Memory observations only if measured; do not claim peak RSS from linear memory limits. Event sequence and first failure retained. RuntimeEvent::to_json() provides a JSON-compatible envelope, elapsed_us and sequence. A consumer can render JSONL or human-readable logs without changing runtime. Request/reply byte metrics count decoded request bytes and bounded serialized replies reaching the boundary, not network wire bytes; aggregate traffic also charges command names. Final linear-memory size is observed at result extraction only. Event output is bounded by the call quota and suppression counter; terminal run event is attempted even after ordinary event suppression. No guarantee of terminal event after process termination or sink panic.

Acceptance: independently assert event order and matching call IDs for success, denial, malformed ABI/JSON, timeout and fresh recovery; check terminal status, counters, metadata-only default and payload bounds. Verify command.request reaches sink before handler entry, not only after run. Test no CAD commands are hardcoded. Record actual Linux/Windows evidence, distinguishing synthetic transport from real CAD.

Change 0068 adds effective transport/run limits to `run.started.details` (`max_command_name_bytes`, `max_request_bytes`, `max_reply_bytes`, `max_calls`, `max_exchange_bytes`, `max_json_depth`, `timeout_us`). `command.attempt.details` contains `declared_name_bytes`, `declared_request_bytes`, `declared_reply_capacity_bytes`, `request_limit_bytes`. These unsigned guest declarations are not verified/charged sizes, and no rejected memory or pointer is logged. Terminal command events include `rejection` (null when not classified), with fixed categories documented in [Change 0068](changes/0068-transport-diagnostics.md). Oversized serialized replies report bounded serialization failure, not an invented actual byte count. Existing charged metrics, event order, suppression, status, authorization and metadata-only defaults are unchanged.

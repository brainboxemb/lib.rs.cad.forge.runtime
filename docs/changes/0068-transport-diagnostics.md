# Change 0068 — Transport rejection observability

Issue #131. Preserve Change 0067 limits, guest, imports/exports, dispatch, consumer ownership, statuses, first-failure behavior and charged metrics. No dependency or permission changes. Additive metadata in existing events, not new event types or raw payload capture.

## Contract

`run.started.details` includes effective `max_command_name_bytes`, `max_request_bytes`, `max_reply_bytes`, `max_calls`, `max_exchange_bytes`, `max_json_depth`, `timeout_us`. `command.attempt.details` includes unsigned ABI-declared `declared_name_bytes`, `declared_request_bytes`, `declared_reply_capacity_bytes`, `request_limit_bytes`. These are untrusted lengths, not observed bytes. No addresses, raw buffer reads, rejected content or extra allocation based on declared sizes. Existing request_bytes/response_bytes counters remain charged/observed as before.

Terminal `command.*.details.rejection` is null for delivered calls or a fixed host classification when available: `boundary_quota`, `boundary_range`, `boundary_name`, `missing_memory`, `call_quota`, `prior_failure`, `request_json`, `reply_json`, `aggregate_quota`, `reply_serialization_limit`, `reply_capacity`, `reply_write`. Other existing handler/deadline errors may leave it null; status retains the first failure. Never imply full serialized size for bounded writer failure. Classifications are not authorization, CAD errors or inferred guest intent. No new events; normal suppression and metadata-only defaults remain. Existing legacy policy default hooks ignore metadata and preserve existing behavior.

## Acceptance

- Unit qualification of actual generic host callback with tiny WAT inputs: quota, range/overlap, name/UTF-8, strict JSON, first-failure blocked subsequent attempt; no handler dispatch, zero charged bytes for pre-decode rejection; no rejected output write; fresh recovery.
- Existing independent Cargo consumer and payload-audit actual guest on Linux/Windows, all 26 unchanged boundary outcomes and exact declared lengths/caps/rejection codes; distinguish successful delivery, reply overlimit, aggregate and malformed JSON. Existing probes and full regression retained. No raw params in default events.
- Document contract and evidence, restore fast; integrate after pending #132 promotion tree is stable. No consumer pin or permission change.

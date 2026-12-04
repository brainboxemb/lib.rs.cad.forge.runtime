# Change 0068 — Transport rejection observability

Issue #131. Preserve Change 0067 limits, guest, imports/exports, dispatch, consumer ownership, statuses, first-failure behavior and charged metrics. No dependency or permission changes. Additive metadata in existing events, not new event types or raw payload capture.

## Contract

`run.started.details` includes effective `max_command_name_bytes`, `max_request_bytes`, `max_reply_bytes`, `max_calls`, `max_exchange_bytes`, `max_json_depth`, `timeout_us`. `command.attempt.details` includes unsigned ABI-declared `declared_name_bytes`, `declared_request_bytes`, `declared_reply_capacity_bytes`, `request_limit_bytes`. These are untrusted lengths, not observed bytes. No addresses, raw buffer reads, rejected content or extra allocation based on declared sizes. Existing request_bytes/response_bytes counters remain charged/observed as before.

Terminal `command.*.details.rejection` is null for delivered calls or a fixed host classification when available: `boundary_quota`, `boundary_range`, `boundary_name`, `missing_memory`, `call_quota`, `prior_failure`, `request_json`, `reply_json`, `aggregate_quota`, `reply_serialization_limit`, `reply_capacity`, `reply_write`. Other existing handler/deadline errors may leave it null; status retains the first failure. Never imply full serialized size for bounded writer failure. Classifications are not authorization, CAD errors or inferred guest intent. No new events; normal suppression and metadata-only defaults remain. Existing legacy policy default hooks ignore metadata and preserve existing behavior.

## Acceptance

- Unit qualification of actual generic host callback with tiny WAT inputs: quota, range/overlap, name/UTF-8, strict JSON, first-failure blocked subsequent attempt; no handler dispatch, zero charged bytes for pre-decode rejection; no rejected output write; fresh recovery.
- Existing independent Cargo consumer and payload-audit actual guest on Linux/Windows, all 26 unchanged boundary outcomes and exact declared lengths/caps/rejection codes; distinguish successful delivery, reply overlimit, aggregate and malformed JSON. Existing probes and full regression retained. No raw params in default events.
- Document contract and evidence, restore fast; integrate after pending #132 promotion tree is stable. No consumer pin or permission change.

## Qualification checkpoint

Independent public Cargo consumer and payload-audit [47388131155](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47388131155) passed Linux/Windows at exact implementation head `4026b84177f109bb8f8545f88d13f82ad433c2aa`. All 26 boundary outcomes/counters unchanged and new metadata verified. [Linux evidence](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47388131155/artifacts/15866844351), [Windows evidence](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47388131155/artifacts/15866909835).

| Actual case | Declared request | Effective request limit | Rejection | Charged request/reply | Dispatch/delivery |
| --- | ---: | ---: | --- | --- | --- |
| Default overlimit | 4097 | 4096 | boundary_quota | 0/0 | 0/0 |
| Opt-in recorded Coupler | 6501 | 16384 | null | 6501/2 | 1/1 |
| Opt-in overlimit | 16385 | 16384 | boundary_quota | 0/0 | 0/0 |
| Oversize reply | 2 | 16384 | reply_serialization_limit | 2/0 | 1/0 |
| Duplicate key | 5014 | 16384 | request_json | 5014/0 | 0/0 |
| Aggregate quota | 4097 | 16384 | aggregate_quota | 4097/0 | 0/0 |

Both platforms identical. Oversize reply size known only from test fixture, not runtime metadata. Continue full extended regression including new WAT unit tests, then restore fast. Change 0067 promotion #132 completed at 24351490284465c5debe08dcd7ea4c0eaf1f14c3; exact new stable consumer gate separate. No pin change.

Retained extended gate [47389774589](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47389774589) passed Linux/Windows on implementation-equivalent head `10f8fb512b977d01069dc225ce7076e9a3dd9549`. Linux explicitly passed actual generic WAT metadata test (eight cases, including first-failure and unchanged output buffers) within all 34 host library tests. Windows configured secondary extended profile retains native/validation coverage; actual public guest payload tests passed separately on Windows above. Restore fast selector before integration. No change to statuses, authorization or resource quotas.

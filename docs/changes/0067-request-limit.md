# Change 0067 — Explicit request-limit opt-in (candidate)

Issue #127; prerequisite Change 0066 / #128. The maintainer asked to continue work after the proposal. This branch is a reviewable feasibility candidate, not an accepted production contract. No merge or consumer repin until explicit approval of the cap and qualification. Default/legacy cap remains 4096 bytes; maximum opt-in candidate 16384 bytes. Reply, aggregate, calls, JSON depth, fuel, memory, deadlines and consumer permission/transaction rules unchanged. No source, dependency or lock updates.

## Proposed public API

`Runtime::load_with_request_limit(bytes: &[u8], config: RuntimeConfig, max_request_bytes: usize) -> Result<Runtime, InitError>` is additive. `Runtime::load` retains exact 4096 behavior and no public struct fields are added. Candidate admits 4096..=16384 only; invalid values return Configuration before module loading. RuntimeInfo.max_request_bytes returns the effective cap. Trust resides in the consumer, not guest data. Source ABI import/export/signature remains v1; guest takes an existing args pointer and length. The approved hash/manifest pair remains mandatory. Legacy staging retains the original named_callback::read_call cap. No CAD policy, source interpretation or payload rewriting.

## Qualification

- Retain all v1 boundary tests and recorded rejected requests from Change 0066, then repeat against the explicit opt-in path: 4097, all seven catalog argument objects and exactly 16384 delivered unchanged via the same generic echo; 16385 denied before handler. Reply edge unchanged. Assert invalid configuration bounds, unchanged default after a separate runtime load, unchanged legacy read_call behavior, disjoint ranges/name/UTF-8/JSON/depth checks, aggregate quota and recovery. No real CAD geometry claim.
- Independent Cargo consumer on Linux/Windows, unchanged guest/source/lock; full regression before integration if approved. Explicitly document effective bounds, actual guest/host pairing and downstream native transport requirements. No merge based on candidate evidence alone.

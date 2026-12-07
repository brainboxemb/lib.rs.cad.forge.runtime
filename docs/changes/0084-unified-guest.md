# Change 0084 — Unified validation and execution guest

Issue #182; follows #73 and Remote #157/#279.

## Decision
One version-bound embedded WASM module and compiled engine/module per consumer Runtime. ABI 4 is an explicit candidate, not an implicit change to ABI 3. Keep the existing execution artifact and zero-import validator during migration. The separate syntax and IR entry points consume the same one-use source/project input as execution. Validation does not register `_forge_host`, does not negotiate transport, and the host supplies only a sticky deny callback (never a consumer handler). The validation and execution calls are serialized via exclusive mutable Runtime access, because epoch watchdogs are engine-wide. Every call uses a fresh bounded store. The existing diagnostic projection remains the shared contract.

## Acceptance
- Exact ABI 4 import/export inventory and checksum; no dependency or CBPF snapshot update.
- Source and project syntax/IR, helper diagnostics, denied callbacks and recovery, rejection of cross-mode reuse, alternating validation/execution on a single compiled Runtime.
- Preserve ABI 3 and zero-import regressions; qualify Linux and Windows before updating Remote's immutable pin.
- Remote must prove actual CAD parity and package contents before retiring old guests or native route. Measure actual package sizes and times, not theoretical compressed savings.

## Evidence
Candidate not qualified. Record CI run and results here before integration.

# Change 0035 — Reusable diagnostic service (#77)

Introduced in [commit 41f50c0b](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/41f50c0b). Original file: `validation-service-module.md`.

Independent modularity prerequisite for #73 and Remote #157. Extract syntax/model validation and sanitized diagnostics from the standalone stdio worker into the existing Wasmtime library as `validate_source(&mut SourceValidator, ValidationMode, &str)`. Mode is typed; source bounds and existing stage/status semantics stay intact. The binary only owns immutable guest/identity, framing and request parsing. No guest, native execution, dependency, lock, process model, CAD permission or consumer change.

Move the existing diagnostic normalization test to the library; retain the binary's independent frame test. The validation-worker build controller now invokes Cargo tests for both library and binary in one command; the actual serial worker test inventory is unchanged. Qualify Linux and Windows with the existing validation-worker profile, then restore fast selection. This is preparation for a library consumer, not approval of in-process execution or standalone worker removal.

## Evidence

Exact head `ac1d118be64ed93ad00bdb53470ce8cd343db94d`, [47297551184](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47297551184): Linux job 144920858334, artifact 15823500227; Windows job 144920858399, artifact 15822691379. Both logs confirm two library units (including moved diagnostic normalization), one separate frame unit and all 11 serial worker source cases, including recovery and no syntax effects. Aggregate green; no source/lock changes after gate. Restore fast. Existing worker packaging and consumer pin remain unchanged.

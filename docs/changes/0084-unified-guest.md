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
Focused Linux/Windows qualification [47883586987](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47883586987) passed on exact candidate `56afeb5746baddcfa8f38305af683f46ff6d14d5`: 17/17 host unit tests and actual unified integration 1/1 on both platforms (52.55 s Linux; 56.04 s Windows). Sticky denied import witness and fresh source/project validation/execution recovery passed. Linux guest 30,503,359 bytes; verified artifact 16087972584 and guest SHA-256 `3afc43e8ea4b43fb5c172efe9e4cc8e12ff5f9a782d2dc70ec3365ff344e3b9d` against manifest and lock. Windows artifact 16087608984. First draft run 47882831907 failed before compilation because of public/private Python definition order; corrected. Retained extended regression [47888410476](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47888410476) passed on Linux and Windows, including ABI 3 and zero-import validation. Restored fast for integration; exact stable pairing remains a separate gate. No consumer pin or production authorization.

## Permanent regression gate

PR #183 squash-integrated on DEV at `75090654bcf1028ed35639f641f084f0b08496eb` after final fast 47890404640. Add the already qualified unified action to the existing extended Linux and Windows profiles, leaving fast and the legacy actions unchanged. The earlier extended gate did not execute ABI 4. This ensures subsequent DEV qualification builds the actual immutable revision and MAIN promotion can reuse exact DEV evidence; use that independently qualified DEV revision only when the promoted tree is identical. No additional CI job or cache lane. This is a required one-time permanent pairing and retained regression, not another experimental build profile.

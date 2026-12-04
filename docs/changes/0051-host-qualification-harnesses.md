# Change 0051 — Separate host qualification harnesses from the reusable library

Issue [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95). Integrated in dev 8f103d00.

## Scope
The fixed guest/Wasmtime runner and synthetic staged CAD executables are qualification tools, not consumer functionality. Move their source under host tests/qualification; keep exact binary names and explicit Cargo targets so the existing independent fixture, watchdog and external side-effect assertions remain unchanged. The fixed/dynamic ABI qualification helper needs private validator internals, so include it only behind an explicit qualification feature. A default host-library build must not compile the fixed runner or qualification-only helpers. Keep temporary validation worker as a normal opt-in compatibility adapter, and staging policy behind its existing opt-in feature until the generic CAD bridge has equivalent coverage. Do not remove any current security tests.

## Acceptance
- Default host build metadata selects no qualification binary; explicit qualification/staged targets remain buildable with their features.
- Existing extended gate runs fixed, source-input, staged ABI and staged-source qualification using the moved harnesses; actual Linux/Windows local examples and worker remain valid.
- No changes to lock identities, guest ABI, resource limits or consumer pins. Remaining model-specific policy removal is a separate functional migration.

## Verification
[PR #98](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/98), [metadata CI 47322205490](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47322205490) passed 76 Python tests and six Cargo locked metadata graphs on each platform. Actual harness compilation and extended regression gate pending.

[Extended CI 47323199942](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47323199942), candidate head `ba7a94edb758cfd959c4db99cb9f133c702f96f7`, passed all selected platforms. Linux 987 s, Windows 1013 s, wall 1027 s. Existing fixed/resource/source/staged and worker regression gates retained. Restore fast; reconcile exact integrated workspace tree and documentation only.

Final fast [47326056883](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47326056883) passed; #98 squash merged at 8f103d006373652e7228a619a8ed6e86c890833f.

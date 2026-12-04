# Change 0049 — Retire bootstrap and relocate reusable runtime crates

Issue [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95). Approved direction 2026-12-04; first mechanical layout migration.

## Scope
The obsolete standalone WASM bootstrap is not in the extended gate or current Remote pin. Its fixed-source feasibility evidence remains reachable at the accepted [previous tree](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/tree/953e98119f961eb7c9eef997d38c71db44e7edaa/experiments/wasm-bootstrap). Remove the obsolete crate, its isolated profiles, and its bootstrap-only test cases. Keep generic guest configuration and lock helpers used by active gates.

Relocate the active guest and Wasmtime host to crates/forge-runtime-guest and crates/forge-runtime-host. Preserve package/binary names, source bytes, exact lock bytes, Cargo profiles, target directories and runtime/ABI behavior in this milestone. Separate the remaining harnesses and consolidate workspace/locks in subsequent changes; a directory move alone is not the final architecture. Remote currently uses an immutable older runtime pin; no repin or compatibility guarantee for new checkout paths without consumer qualification.

## Acceptance
- No tracked experiments directory, obsolete profile or active path reference to the removed bootstrap.
- Preserve all current extended qualification actions and model/security regressions. Only bootstrap feasibility-only tests are retired; keep shared helper tests.
- Verify remaining three locks are byte-identical; source and dependency inventory now lists only active crates.
- Run targeted source/dependency inventory, actual Linux/Windows local examples, final fast and extended before promotion.
- Document remaining package-name and harness cleanup and consumer migration in #95/#179.

## Verification
[PR #96](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/96): tree inspection confirmed all three retained Cargo.lock Git blob hashes identical to 953e9811, and no tracked experiments paths. [Source inventory CI 47319438353](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47319438353) passed 72 Python tests and actual three-lock source inventory; dependency metadata and local examples follow.

[Dependency metadata CI 47319630441](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47319630441) passed all six remaining feature/target graphs on Linux and Windows, with 72 Python tests on each. All resolved package counts match the prior active graphs; no missing declared licensing metadata. This is not a completed licensing audit.

[Local examples CI 47320289045](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47320289045) passed all five actual invocations on both Linux and Windows with unchanged retained locks. Linux restored the previous 1060 MiB dependency cache; guest compile 3.55 seconds. This is path migration proof, not a measured reduction in cache size. Final fast restored; extended remains required before main promotion.

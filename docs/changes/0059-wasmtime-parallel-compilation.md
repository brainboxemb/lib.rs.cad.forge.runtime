# Change 0059 — Evaluate standard Wasmtime parallel compilation

Refs [#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90), [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95). Experimental candidate stacked on Change0058 for a contiguous index; reconcile onto dev after #106 before any integration. No production authorization or implicit lock update.

## Evidence and scope
Warm dev run [47326961482](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47326961482) measured 35.456 s fixed guest JIT and 35.061 s staged fixed guest construction. This is separate from Cargo compilation. The pinned Wasmtime 48.0.10 metadata in artifact 15838800405 declares `parallel-compilation = [dep:rayon, std]`; it is excluded by the current explicit default-features=false feature list. Rayon requires additional dependencies. Prefer the standard upstream option over precompiled executable serialization, unsafe deserialization or a custom JIT cache.

## Design
Resolve the candidate graph using ordinary Cargo metadata in a temporary Git archive of the exact checkout; start with the committed lock, enable only Wasmtime parallel-compilation in the copied root manifest, and let Cargo resolve the newly required edges. Never regenerate the accepted lock, alter the real checkout or publish artifacts as a release. Require every original package identity (including source and checksum) unchanged; allow only new registry packages in the expected Rayon dependency family (rayon, rayon-core, crossbeam-deque, crossbeam-epoch, crossbeam-utils, either). Record new identities, changed existing dependency edges, exact candidate lock SHA and candidate lock bytes for review. The one-shot resolution profile belongs only to the experimental branch and is removed before integration.

A subsequent candidate may use the reviewed exact lock with `--locked` and only that feature, preserve existing compiler, sandbox, watchdog, ABI, memory/fuel/epoch/deadline settings, and run all fixed/dynamic/staged and worker qualification. Measure both compilation cost and actual guest initialization, repeated warm execution, size and external dependencies. Do not equate parallel execution with relaxed resource limits. No change to generic workflow/action or consumer pins.

## Acceptance
- Candidate lock inventory contains no removed/replaced prior package identities or unrelated additions; report dependency licenses for added graph and review explicit delta.
- Independently qualify actual host/guest/worker and Git consumer on Linux/Windows before any integration. Record JIT and warm CI timing against comparable baseline, including runner differences.
- If improvement is not demonstrated, or dependency/security/regression cost is unacceptable, discard experiment. Do not merge a resolution-only profile or release a candidate.

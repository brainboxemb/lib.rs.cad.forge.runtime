# Change 0056 — Standard successful-build dependency caching and independent narrative scheduling

Issues [#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90), [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95), coordinated with [Remote #179](https://github.com/brainboxemb/tool.cad.forge.remote/issues/179). Candidate; follows Change0055. Shared workflow/action must match Remote before integration.

## Measured defect
Warm dev [run 47326961482](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47326961482) passed in 480 s. Linux restored exact 942,458,848-byte cache and compiled native/first guest/first host in 4.67/3.75/3.29 s. Windows restored exact 1,040,688,010-byte cache, guest compiled in 4.87 s, but six external Cranelift/Wasmtime crates rebuilt during the 118 s host phase. The preceding cancelled dev run [47326250137](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47326250137), Windows job 145018496299, restored a fallback key, was cancelled during native runtime tests before host compilation, and nonetheless saved that exact new cache (cache-on-failure:true). Next run 47326590875 restored it as a full key match. An exact cache match is not proof of a complete dependency graph.

## Design
Use standard Swatinem/rust-cache options only: explicitly disable workspace crate and Cargo binary caching, and save only on successful jobs (cache-on-failure:false). Preserve existing dependency source/target caches, standard key computation and scoped trust defaults. No custom cache branch, binary package or new cache provider. Do not invalidate every old key gratuitously; Change0055 changes the manifest identity, so a completed full dev build should seed the next exact key. Existing incomplete immutable cache entries may still miss individual crates; if that persists, measure and reset that lane separately.

A narrative-only dev push must not cancel an in-flight full qualification. Keep workflow-level supersession for a single PR ref; other invocations have unique run IDs. Resolve the profile before grouping dev build jobs. Separate narrative and non-narrative Linux verify lanes; platform qualification uses per-runner heavy lanes. Manual dispatch is independent. A newer heavy dev build can supersede an older heavy job, but a narrative job cannot. Keep the existing required ci aggregate and every gate intact.

## Acceptance
- Structural tests assert standard cache options, separate concurrency lanes and unchanged required aggregate status.
- Coordinate shared action/workflow bytes with Remote; no merge until matching accepted policy.
- Observe actual narrative-only dev event while full dev qualification runs; prove it does not cancel the latter. Verify cancellation/failure no longer saves Rust cache.
- Measure subsequent successful full dev cache and warm compilation. No claim that all existing partial caches are repaired; narrow profiles may still leave a subset, inspect before any further cache policy.

## Integration and real event evidence
#104 integrated at dev 96e72dc2 after fast run 47331947402 and exact shared workflow/action parity with Remote dev. Extended dev run 47332821415 started both Linux and Windows. Narrative-only #101 merged as 749682aa while those jobs were active. Its actual dev run 47333201049 passed plan-only, with 84 Python tests and no Rust or secondary platform, in 50 s. Both earlier extended jobs were still in progress at completion; neither was cancelled. This establishes the real concurrent narrative event behavior. Full heavy result and warm cache measurement remain pending at recording.

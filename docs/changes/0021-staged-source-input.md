# Change 0021 — Dynamic source with checked staged callbacks (#52)

Introduced in [commit 96556af7](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/96556af7). Original file: `staged-source-input.md`.

This qualification combines the source-input ABI (#49) and the reusable host (#51) in the same VM and the same typed StagePeer. The combined module has only forge_stage.call as an import. Both fixed and dynamic modes share Wasmtime configuration, callback checks, deadlines, transaction and result checks. No new dependencies or lock changes.

The first dynamic gate supplies two distinct literal Box models and exercises syntax error, caught denied command, invalid input and fresh recovery against a synthetic peer. Real CAD is qualified in Remote #124. The initial typed command subset remains Box/measure, not the general Forge backend. No desktop publication and no production Run gate.

The dynamic-source CI profile is independent of the existing fixed callback and compile-only source gates. The synthetic peer computes replies from validated source-derived box dimensions; it is not evidence that SolidCraft executed a model. Reconcile this branch with dev after #51 is qualified and merged, then repeat applicable gates.

Exact initial head 896300fa74b36bb59ac04e16b121260576cd9cda qualified Linux run 47167154527, job 144470267506, artifact 15755469038: 41 controller tests and all five dynamic source/callback cases passed; invalid input rejected. Reconcile onto qualified and merged #51 (9113cb30720af935860181e5ec84c4dcdd0e6d45). Run both fixed WAT/Python and dynamic source callback gates on the integrated host before merge. Synthetic CAD only, no publication or product execution permission.

2026-12-03 — Integrated dynamic source + checked callback host qualified at 4a87627a272be39989ce1fab0157be8d181adfa8, run 47172912659, job 144490851983: combined fixed and dynamic gate passed. Synthetic peer only; no real desktop publication or production Run permission. Restore fast. Next consumer integration is Remote #124 (independently qualified fixed actual CAD gate), then combine dynamic source with real CAD.

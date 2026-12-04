# Change 0053 — Reuse the shared narrative-only CI policy

Issue [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95); coordinated with [Remote #179](https://github.com/brainboxemb/tool.cad.forge.remote/issues/179). Integrated in dev 5cfa42b8.

## Design
Adopt the exact shared workflow and build action already on Remote dev 7879c224699918d536664b1a7d0d44830eb7f195, including BUILD_DIFF_BASE and optional rust_cache_lane. Keep the existing required ci check, and use the existing Python-only plan profile for narrowly allowlisted narrative-only additions/modifications. Use the actual checked-out tree compared with its verified event-base first parent. Missing, stale, non-first-parent, empty, renamed, deleted, mode-changed and mixed changes fall back to the normal gate. Explicit requested profiles and target/action overrides are never replaced. Adapt the allowlist to Runtime's narrative docs and numbered index; exclude release policy, packaged manuals, license and executable/generated inputs. No paths-ignore filter on the required workflow. No proof of runtime qualification is inferred from a docs-only check.

## Acceptance
- Real temporary Git repositories cover narrative edits and all fail-closed cases; verify the exact shared workflow/action bytes match Remote reference.
- Qualify normal fast and explicit extended selection unchanged; exercise a narrative-only PR on the integrated branch and inspect its plan and required status. No Rust setup, dependency cache, native or guest build for that PR.
- Dependency-only cache settings remain a coordinated follow-up; do not change the cache format or publish binaries.

## Verification
[PR #99](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/99), [fast CI 47323414690](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47323414690) passed in 61 s wall time. Both shared workflow/action files byte-identical to Remote dev 78a4a967 at reconciliation. Actual narrative-only PR proof follows integration; no Rust gate is waived based solely on these unit tests.

Final fast [47326372195](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47326372195) passed, #99 merged to dev at 5cfa42b844a1f6795348b14004347b54fe462369. Actual narrative-only PR proof follows.

Real event acceptance: [PR #101, CI 47327094797](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47327094797) passed in 27 s wall time, primary 11 s. Both plan and verify report profile=plan, rust_enabled=false, matrix=[]; 82 Python tests passed, required ci green. No Rust setup, dependency cache restore or native/WASM compilation. Change0056 (#104) subsequently separated narrative and heavy dev scheduling. This reconciled PR is intended to exercise an actual narrative-only dev push concurrently with the extended Change0056 gate; no runtime qualification inferred.

# Change 0025 — Focused development and no duplicate review-state builds

Introduced in [commit 3f86bb25](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/3f86bb25). Original file: `ci-focused-development.md`.

2026-12-03: parallel workflow is merged and tested. Runtime #60 run 47208265796 passed; changing the qualified draft to ready started duplicate 47209619871.
Remove only ready_for_review from PR event types. Draft PRs already run
on open and synchronize; reopen still runs CI. Ready alone does not
change any source or remove a required check. If a failed job is flaky,
rerun only the failed job(s) on the same head; new content triggers CI.
Keep the aggregate ci gate and the automatic extended dev/main policy.

Restore small fast build.yml after integration so new development
branches do not accidentally inherit a full release qualification.
Select the smallest relevant profile deliberately:
- fast: core source/contract changes
- runtime/preview: native interpreter or frozen inventory changes
- wasmtime-source-input: syntax or isolated IR host changes
- wasmtime-resources: resource or capability boundary changes
- wasmtime-staged-combined: staged callback ABI changes
- wasmtime-qualify: guest compiler/ABI/sandbox changes affecting all variants
The selected PR profile is not a full release qualification. Dev push and
main PR always use the configured extended profile. All inventories,
resource limits and packaging gates remain unchanged.

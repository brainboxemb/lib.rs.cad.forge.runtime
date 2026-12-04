# Change 0044 — Measured development build performance

Issue [#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90). Status: candidate, qualification pending.

## Motivation
Keep the ordinary edit/test loop fast. Actual full promotion runs are much slower than fast PRs, especially when main lacks a reusable Rust cache.

## Design
- Keep the fast/default and extended promotion gates, all test inventories and exact acceptance checks intact.
- Move the verified upstream Python blob cache to the existing profile-independent exact cache mechanism, keyed by frozen source inventory bytes and RustPython revision. Do not mix it with the ordinary cache; all fetched or cached blobs still pass content verification.
- Add optional advisory per-profile action-time budgets to ci.yml, recorded by the controller and displayed in the existing job timing summary. Only a complete successful normal profile is evaluated; action overrides and partial failures do not produce a misleading budget result. No time-based failure or skip.
- See [CI performance](../ci_performance.md) for measured wall time, cache findings and the deferred main promotion evidence design. Generic workflows/actions remain unchanged.

## Acceptance
Fast gate passes; unit tests prove cache identity remains stable across profile/CI-policy changes and changes on source inventory changes, and advisory budgets never substitute for qualification. Compare subsequent full builds with recorded baseline. Do not claim a cold-cache speedup before measurement.

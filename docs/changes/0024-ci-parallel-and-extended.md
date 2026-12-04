# Change 0024 — Faster CI: parallel platform qualification and post-integration extended checks

Introduced in [commit 182a1e89](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/182a1e89). Original file: `ci-parallel-and-extended.md`.

2026-12-03 maintainer approved prioritizing CI optimization. Supersedes only
the Linux-first scheduling decision in the 2026-12-02 CI structure change.
A short read-only plan job derives profile and platform matrix from ci.yml
and build.yml; Linux and secondary runners now depend only on this plan.
Keep the required ci check name as an always-run aggregate: every selected
platform must succeed, and secondary skip is valid only for an empty matrix.
Do not publish evidence for unqualified binaries. Existing per-platform
evidence and preview packaging remain unchanged.

Development PRs to dev use their explicit build.yml selection (prefer
smallest relevant profile); manual dispatch retains an explicit override.
Push to dev after integration and PR to main automatically select the
stable extended_profile (extended). Older dev extended runs are superseded
by newer commits, not by PR runs. Extended retains native Linux/Windows and all four Wasmtime qualification actions. Explicit qualify still supports macOS.
No test inventory is removed; a targeted success is not a full release gate.

Runner provisioning installs only missing explicit packages, no optional
APT recommendations, bounded HTTP(S) timeout/retries. Separate verified source/diagnostic input caches from Rust targets; configure Rust-cache with the actual experimental workspace and target paths, selected by actions, preserving lock/toolchain keying.
Cache fallback restores only checksum-verified source/host inputs; Cargo
cache remains compiler/lock keyed. Do not treat cached files as qualification.
Cold cache or package changes may still cost time; measure CI before/after.

First PR selects preview to exercise actual parallel runner dispatch
without requiring unrelated full qualification. No product or lock changes.

# Change 0026 — Avoid rebuilding the Forge WASM dependencies for each ABI variant

Introduced in [commit 045ad21e](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/045ad21e). Original file: `wasm-single-codegen-profile.md`.

Measured from reusable validator run 47201221949: the fixed resource
action compiled 317 crate units (265 unique crate names); the subsequent
source-input action compiled 169 units, including 163 crate names that
had already been compiled in the preceding action. RustPython, stdlib,
compiler, parser and bigint were among the duplicated dependencies.
The fixed fixture guest used Cargo dev opt-level 0; dynamic and staged
guests used opt-level 1. This invalidated the shared target fingerprint.

Use one explicit guest build environment with opt-level 1 (already
qualified for dynamic and staged variants), same target directory and
exact existing entropy-denial/linker memory/stack flags. Keep each
separate guest feature set and each exact ABI, independent reference,
resource/capability/callback test. Do not combine ABI variants or cache
qualification results. The fixed guest binary changes, so require the
complete Wasmtime qualification, including resource/fuel/epoch/stack
canaries and all independent model references. Measure the actual
compiler output and duration; cold cache, runner and dependency versions
can affect comparisons. No lock change.
Stacked on CI #60; do not merge until parent and full new gate.

2026-12-03: full 47209151807 passed at exact head 5353e3a59e8e05967f0d8e22d51651be9c0187d2. Linux job 587.2s versus prior 1024.5s. Fixed resource action 389.6s, source-input 65.9s (prior 219.7s). Fixed compile 317 units, subsequent source-input one unit (forge-wasm-fixtures itself), versus prior 169 units / 163 duplicated crate names. Cache/runner conditions vary, but duplicate dependency compile elimination is measured. All resource/capability/callback and independent reference checks remain green. Reconcile qualified codegen blobs unchanged onto #60/#62 dev with fast PR profile; extended dev will run all gates on integrated commit.

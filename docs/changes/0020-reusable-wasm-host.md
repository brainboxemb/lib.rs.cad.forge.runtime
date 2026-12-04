# Change 0020 — Reusable checked Wasmtime host (#50)

Introduced in [commit 9113cb30](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/9113cb30). Original file: `reusable-wasm-host.md`.

Refs #8/#42/#48 and Remote #49/#119. The final execution architecture is the shared WASM Forge runtime for all authored source, with the consumer owning only the backend adapter. This slice extracts the existing qualified Wasmtime callback and fixed Python invocation from the test binary into the existing Wasmtime crate's library. Both WAT and RustPython harnesses consume the same callback implementation; no second VM, CAD worker or transport.

The host passes a typed StageCommand and the existing transaction's remaining callback deadline to a trusted StagePeer, not raw guest native command text. Adapter must enforce that duration across I/O and discard staging on failure; Wasmtime epoch alone cannot stop native blocking I/O. Validate both memory ranges, minimum output capacity (4 KiB for the current normalized fixed replies), exact ABI, input/output limits, strict typed policy, fatal latch and actual normalized reply before delivery. Fresh Store, same fuel/memory/stack/epoch caps; actual guest result determines engine_finished, and independent reopen and exact current binding still determine publication. No guest token or synthetic permit. Existing synthetic peer is now explicitly only a test adapter, not built into the host. Existing 18 WAT and nine fixed Python cases are the required regression gate.

No arbitrary source or native production execution grant, dependency/lock change or consumer pin change. Remote #122 supplies the separately qualified real bounded adapter; next connect it via the typed peer interface in a direct Rust consumer experiment, then combine the host with the source-input mode of #48. Fixed Box is only a vertical integration checkpoint, not the finished command surface.

Initial qualification: run 47164184407 (Linux), 40 controller tests, 18 WAT and 9 fixed Python regressions green; artifact 15753529821. Reconcile against #49 source-input milestone and re-run combined gate before merging.

Reconciled source-input + reusable host tree qualified at 12f80a3942b863b1ae2b8150b6c1d05090d8a081: CI 47165884013, job 144465725633, artifact 15757145247; 41 controller tests, all 18 WAT and all nine Python callback regressions passed. Restore fast before merge. Dynamic staged source remains in #53; actual CAD consumer in Remote #124.

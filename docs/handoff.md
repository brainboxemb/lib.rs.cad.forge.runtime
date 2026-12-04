# Agent handoff

Updated 2026-12-04. This file on dev is leading; main is a stable integration snapshot. Active issues [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95), [#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90). Read [plan](plan.md), [Rust standard](rust_standard.md), [design](design.md), [developer manual](developer_manual.md), [CI performance](ci_performance.md), and [change index](changes/README.md). Historical evidence belongs in [log](log.md) and numbered changes.

## Accepted baseline
- Forge DEV Step0077 at b54cb6c0c267fe2c4a6695e985156bc78d1f9f34; RustPython 0.6.1 development revision a38bf3b54f78e3346f5a64e8b1201caeea4cc14b, Rust 1.99.1, Wasmtime 48.0.10. Preserve pins.
- Main #102 merged at c8a7b0dd: standard Cargo workspace, modular libraries and independent Git consumer (#100, actual Linux/Windows). No release. Dev #103 merged at 0cb296a7, current zero-import guest default and fixed fixtures opt-in; actual local examples Linux/Windows passed in PR run 47329139963; full extended dev run 47331513593 also passed.
- Dev #104 integrated at 96e72dc2: standard successful-job-only Rust cache and independent narrative scheduling. Shared CI/action bytes match Remote dev; fast 47331947402 passed. Actual narrative-only dev run 47333201049 passed while both extended dev jobs remained active; full cold 47332821415 and warm 47336005655 passed. Exact dependency caches restored on both OS; Windows host 7.69s, Linux 2.40s.
- Existing Remote and plugin pins remain unchanged; native trusted preview and validation worker are compatibility routes until qualified migration. Generic real CAD authorization is not complete.

## Next tasks
1. #90/#95: finish Change0056 actual concurrent dev event proof and warm measurement. #105 / Change0057 actual Git consumer and size evidence passed both platforms (47332884968), final fast 47334602366, merged dev 69ff2516. Change0058 #106 preview passed 26 tests both OS (37.09/60.12s native tests), final fast and integration pending. #107 / Change0059 is an isolated Wasmtime feature experiment, no accepted dependency change. Profile Wasmtime JIT; do not reduce tests or introduce custom cache infrastructure. Coordinate shared CI with Remote [#179](https://github.com/brainboxemb/tool.cad.forge.remote/issues/179). Promote only qualified dev.
2. #73 / Remote #157: public reusable Wasmtime library, generic version-bound capability registry, independent tests. Retire native/worker routes only after actual consumer acceptance; no model-specific production policy.
3. #83: Forge DEV license remains UNKNOWN ([#359](https://github.com/brainboxemb/lib.py.cad.forge.DEV/issues/359)); development and integration continue. Release bundled Forge only after distribution rights, scope and explicit approval are resolved. No tag yet.

## Constraints
Main stable, dev leading, squash work branches into dev; merge-commit promotion. Never silently upgrade dependency/source pins or skip required qualification. Keep handoff concise; historical evidence goes into log or numbered changes.

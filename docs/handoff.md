# Agent handoff

Updated 2026-12-04. Dev is leading; main is a stable integration snapshot. Active issues [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95), [#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90), [#83](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/83). Read [plan](plan.md), [design](design.md), [Rust standard](rust_standard.md), [developer manual](developer_manual.md), [CI performance](ci_performance.md) and [change index](changes/README.md). Historical evidence belongs in numbered changes or [log](log.md).

## Accepted baseline
- Forge DEV Step0077 at b54cb6c0c267fe2c4a6695e985156bc78d1f9f34; RustPython 0.6.1 development revision a38bf3b54f78e3346f5a64e8b1201caeea4cc14b, Rust 1.99.1, Wasmtime 48.0.10. Preserve pins and 346 accepted lock identities.
- Main #102 c8a7b0dd: standard workspace, modular libraries and independent Git source consumer. Dev #103/#104/#101/#105/#106 integrated at 7fe1bb67; full warm dev 47337626569 passed, 334 s aggregate, exact cache on both OS; native 26 tests, all 49 fresh model cases. #108 full main promotion in progress; preserve exact dev head until completed. No release.
- Shared workflow/action byte-identical to Remote dev. Actual docs-only dev event 47333201049 passed without cancelling heavy dev 47332821415. Existing consumer pins unchanged; native trusted preview and validation worker are compatibility routes until actual migration.

## Next tasks
1. #90/#95: finish #108 promotion and check actual main cache behavior. #107 / Change0059 is an isolated Wasmtime parallel compiler experiment: exact reviewed Cargo candidate adds four Rayon/Crossbeam identities (346→350, no previous package replacements), not integrated. Full candidate 47337589956 and controlled compiler benchmark pending. #109 is temporary Linux native profile comparison, never merge its one-shot profile. Do not reduce gates or add custom caches. Coordinate shared CI with Remote [#179](https://github.com/brainboxemb/tool.cad.forge.remote/issues/179).
2. #73 / Remote #157: generic version-bound capability registry and direct reusable host migration. Retire native/worker routes only after actual consumer acceptance; no model-specific production policy or CAD publication authorization.
3. #83: Forge DEV license remains UNKNOWN ([#359](https://github.com/brainboxemb/lib.py.cad.forge.DEV/issues/359)); development and integration continue. Release bundled Forge only after distribution rights, scope and explicit approval are resolved. No tag yet.

## Constraints
Main stable, dev leading, squash work branches into dev; merge-commit promotion. Never silently upgrade dependency/source pins or skip required qualification. Keep handoff concise and check current GitHub branch/PR/run state before changes.

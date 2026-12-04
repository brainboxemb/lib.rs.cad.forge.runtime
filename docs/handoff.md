# Agent handoff

Updated 2026-12-04. Dev is leading; main is a stable integration snapshot. Active issues [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95), [#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90), [#83](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/83). Read [plan](plan.md), [design](design.md), [Rust standard](rust_standard.md), [developer manual](developer_manual.md), [CI performance](ci_performance.md) and [change index](changes/README.md). Historical evidence belongs in numbered changes or [log](log.md).

## Accepted baseline
- Forge DEV root-layout snapshot/step0077 at 4ceb1a4873b30f6696bf39e38380970ac966a95c; RustPython 0.6.1 development revision a38bf3b54f78e3346f5a64e8b1201caeea4cc14b, Rust 1.99.1, Wasmtime 48.0.10. Preserve source/toolchain pins; #108 main has 346 lock identities, #107 dev has 350 with exactly four reviewed additions; no prior identity replaced.
- Main #108 merged cec0cd3c, full Linux/Windows 47337708164 passed. Qualified dev #103/#104/#101/#105/#106 at 7fe1bb67: warm 47337626569 passed, 334 s aggregate, exact cache on both OS; native 26 tests, all 49 fresh model cases. Main first promotion with new cache policy was cold; check trusted main cache warming. No release.
- Shared workflow/action byte-identical to Remote dev. Actual docs-only dev event 47333201049 passed without cancelling heavy dev 47332821415. Existing consumer pins unchanged; native trusted preview and validation worker are compatibility routes until actual migration.

## Next tasks
1. #90/#95: #107 / Change0059 exact Cargo candidate adds four Rayon/Crossbeam identities (346→350, no prior replacements); full candidate 47337589956, controlled ABBA benchmark 47338923197 (~63% lower module compile time both OS) and independent consumer/notice 47339548435 passed. Final fast 47340285371 passed, #107 squash merged at dev 25ebe14a after #108. Measure actual integrated full dev and subsequent warm gate. #109 Linux native host-profile comparison passed, warm test 4.65 vs 46.79 s; Windows comparison pending. Never merge its one-shot profile. Do not reduce gates or add custom caches. Coordinate shared CI with Remote [#179](https://github.com/brainboxemb/tool.cad.forge.remote/issues/179).
2. #73 / Remote #157: generic version-bound capability registry and direct reusable host migration. Retire native/worker routes only after actual consumer acceptance; no model-specific production policy or CAD publication authorization.
3. #83: Forge DEV license remains UNKNOWN ([#359](https://github.com/brainboxemb/lib.py.cad.forge.DEV/issues/359)); development and integration continue. Release bundled Forge only after distribution rights, scope and explicit approval are resolved. No tag yet.

## Constraints
Main stable, dev leading, squash work branches into dev; merge-commit promotion. Never silently upgrade dependency/source pins or skip required qualification. Keep handoff concise and check current GitHub branch/PR/run state before changes.

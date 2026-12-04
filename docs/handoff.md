# Agent handoff

Updated 2026-12-04. Dev is leading; main is a stable integration snapshot. Active issues [#111](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/111), [#73](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/73), [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95), [#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90), [#83](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/83). Read [plan](plan.md), [design](design.md), [Rust standard](rust_standard.md), [developer manual](developer_manual.md), [CI performance](ci_performance.md) and [change index](changes/README.md). Historical evidence belongs in numbered changes or [log](log.md).

## Accepted baseline
- Qualified candidate #113: Forge DEV root-layout snapshot/step0085 at c3458f1360f5f3eaba64eef70535c8489f975e6c; RustPython 0.6.1 development revision a38bf3b54f78e3346f5a64e8b1201caeea4cc14b, Rust 1.99.1, Wasmtime 48.0.10. Preserve source/toolchain pins; #108 main has 346 lock identities, #107 dev has 350 with exactly four reviewed additions; no prior identity replaced.
- Main #108 merged cec0cd3c, full Linux/Windows 47337708164 passed. Qualified dev #103/#104/#101/#105/#106 at 7fe1bb67: warm 47337626569 passed, 334 s aggregate, exact cache on both OS; native 26 tests, all 49 fresh model cases. Main first promotion with new cache policy was cold; check trusted main cache warming. No release.
- Shared workflow/action byte-identical to Remote dev. Actual docs-only dev event 47333201049 passed without cancelling heavy dev 47332821415. Existing consumer pins unchanged; native trusted preview and validation worker are compatibility routes until actual migration.

## Next tasks
1. #111: root-layout snapshot/step0077 migration #112 integrated at 66bd86f7, dev extended 47344320230 passed. S85 candidate #113 passed Linux/Windows full + independent Git consumer 47344667946, 53 references (all 49 previous source/IR objects unchanged), 175 Python files/97 frozen fixture records. Restore fast selection; integrate only after final fast gate. #109 benchmark closed without merge; no further speculative CI optimization. #107 dev full gate 47340562510 passed; trusted main cache warm 47340345518 passed.
2. #73 / Remote #157: generic version-bound capability registry and direct reusable host migration; concrete first synthetic Box/Sphere slice recorded in #73, awaiting review; reuse six-i32 named ABI and common host lifecycle. Retire native/worker routes only after actual consumer acceptance; no model-specific production policy or CAD publication authorization.
3. #83: Forge DEV license remains UNKNOWN ([#359](https://github.com/brainboxemb/lib.py.cad.forge.DEV/issues/359)); development and integration continue. Release bundled Forge only after distribution rights, scope and explicit approval are resolved. No tag yet.

## Constraints
Main stable, dev leading, squash work branches into dev; merge-commit promotion. Never silently upgrade dependency/source pins or skip required qualification. Keep handoff concise and check current GitHub branch/PR/run state before changes.

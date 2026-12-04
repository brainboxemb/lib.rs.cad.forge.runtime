# Agent handoff

Updated 2026-12-04. Dev is leading; main is a stable integration snapshot. Active issues [#73](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/73), [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95), [#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90), [#83](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/83). Read [plan](plan.md), [design](design.md), [Rust standard](rust_standard.md), [developer manual](developer_manual.md), [CI performance](ci_performance.md) and [change index](changes/README.md). Historical evidence belongs in numbered changes or [log](log.md).

## Accepted baseline
- Integrated #113 at af884221: Forge DEV root-layout snapshot/step0085 at c3458f1360f5f3eaba64eef70535c8489f975e6c; RustPython 0.6.1 development revision a38bf3b54f78e3346f5a64e8b1201caeea4cc14b, Rust 1.99.1, Wasmtime 48.0.10. Preserve source/toolchain pins; #108 main has 346 lock identities, #107 dev has 350 with exactly four reviewed additions; no prior identity replaced.
- Main #116 promoted exact dev ce889534 (tree identical) via merge commit 047b3cb8, promotion 47352416814 and integrated dev 47351129617 passed Linux/Windows; main cache warm 47353495843 started. No release. #109 benchmark closed without merge; no further speculative optimization.
- Shared workflow/action byte-identical to Remote dev. Actual docs-only dev event 47333201049 passed without cancelling heavy dev 47332821415. Existing consumer pins unchanged; native trusted preview and validation worker are compatibility routes until actual migration.

## Next tasks
1. #111 closed: S85 root-layout snapshot #113 integrated at af884221; integrated extended 47345986080 passed. 53 references, all 49 previous source/IR objects unchanged; 175 Python files/97 frozen fixture records. Preserve source/lock pins. #109 benchmark closed without merge; no further speculative CI optimization.
2. #73 P0: maintainer approved consumer-first architecture 2026-12-04; #117 closed without merge. Read [API](api.md), [observability](observability.md), [Change 0064](changes/0064-consumer-contract.md). Deliver generic command transport + consumer facade + live command events + probes, independent Cargo consumer and Linux/Windows evidence, then promote and hand off to Remote immediately. No native CAD schema mirror, effect types or shape-specific grants. Keep existing immutable pins until consumer migration; remove legacy after migration. No new release or publication authorization.
3. #83: Forge DEV license remains UNKNOWN ([#359](https://github.com/brainboxemb/lib.py.cad.forge.DEV/issues/359)); development and integration continue. Release bundled Forge only after distribution rights, scope and explicit approval are resolved. No tag yet.

## Constraints
Main stable, dev leading, squash work branches into dev; merge-commit promotion. Never silently upgrade dependency/source pins or skip required qualification. Keep handoff concise and check current GitHub branch/PR/run state before changes.

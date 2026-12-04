# Agent handoff

Updated 2026-12-04. This file on dev is leading; main is a stable snapshot. Active work: issue #95; [PR #96](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/96) is integrated in dev 84e16245; [PR #97](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/97) integrated in dev 8a437d28; actual examples and final fast passed. Next [PR #98](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/98) host harness/shared metadata integrated in dev 8f103d00 (extended and fast passed); [PR #99](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/99) narrative-only CI integrated in dev 5cfa42b8; [PR #100](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/100) independent Git consumer integrated in dev 85d79123; actual Linux/Windows and final fast passed. Read [plan](plan.md), [Rust standard](rust_standard.md), [design](design.md), [developer manual](developer_manual.md), and [change index](changes/README.md). Historical evidence: [log](log.md) and numbered changes.

## Accepted baseline
- Forge DEV Step0077 at b54cb6c0c267fe2c4a6695e985156bc78d1f9f34; RustPython 0.6.1 development revision a38bf3b54f78e3346f5a64e8b1201caeea4cc14b, Rust 1.99.1, Wasmtime 48.0.10. Preserve pins.
- Main #92 merged at ce4e230d; dev includes #93/#94/#96–#100 (85d79123); keep this exact head stable through full dev and main qualification. Check live CI and branch heads before subsequent promotion.
- Existing Remote and plugin pins remain unchanged; native trusted preview and separate validation worker are compatibility routes until qualified migration. Generic real CAD authorization is not complete.

## Next tasks
1. [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95): apply standard modular Rust architecture. Retire obsolete bootstrap; migrate active guest and host crates and test harnesses; one lock/workspace if compatible; preserve source and dependency identities. Simplify CI around standard Cargo; measure cold/warm actual compilation and test time. Coordinate Remote [#179](https://github.com/brainboxemb/tool.cad.forge.remote/issues/179). No additional bespoke cache infrastructure. Narrative-only CI is integrated, but workflow-level concurrency still cancels a previous dev run on any push; hold this documentation PR until active extended qualification completes. Coordinate a standard concurrency correction with Remote #179.
2. #73 / Remote #157: public reusable Wasmtime library, generic version-bound capability registry, independent tests. Retire native/worker routes only after actual consumer acceptance; no model-specific production policy.
3. #83: Forge DEV license remains UNKNOWN ([#359](https://github.com/brainboxemb/lib.py.cad.forge.DEV/issues/359)); development and integration continue. Release bundled Forge only after distribution rights, scope and explicit approval are resolved. No tag yet.

## Constraints
Main stable, dev leading, squash work branches into dev; merge-commit promotion. Never silently upgrade dependency/source pins or skip required qualification. Keep handoff concise; historical evidence goes into log or numbered changes.

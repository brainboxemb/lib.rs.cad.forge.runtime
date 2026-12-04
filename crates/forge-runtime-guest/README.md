# Forge runtime guest

Current guest crate (transitional Cargo package name forge-wasm-fixtures). Embeds the exact pinned Forge and RustPython sources. Source-input validation and staged callbacks remain independently qualified. The existing fixed-fixture harness is retained pending test separation; it is not an additional production execution route.

See [design](../../docs/design.md), [developer manual](../../docs/developer_manual.md) and [change 0049](../../docs/changes/0049-regular-runtime-crates.md). Historical bootstrap and fixed-fixture evidence is preserved at [the previous accepted tree](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/tree/953e98119f961eb7c9eef997d38c71db44e7edaa/experiments/wasm-forge-fixtures).

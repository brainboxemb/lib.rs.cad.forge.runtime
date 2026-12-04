# Forge runtime host

Reusable Wasmtime host, source validation and bounded ABI/policy modules (transitional Cargo package name forge-wasmtime-probe). The optional compatibility worker remains under src/bin. Fixed/dynamic and synthetic staged qualification executables live under tests/qualification and are explicit feature-gated Cargo targets, not default host-library functionality. Generic production CAD authorization remains separate.

See [design](../../docs/design.md), [developer manual](../../docs/developer_manual.md) and [change 0049](../../docs/changes/0049-regular-runtime-crates.md). Prior experimental evidence is preserved at [the previous accepted tree](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/tree/953e98119f961eb7c9eef997d38c71db44e7edaa/experiments/wasmtime-probe).

# Change 0004 — exact upstream syntax-range fix


Published 0.6.0 passes every original model IR, permission behavior and all but the unclosed-bracket source location. The official Nov 30 prerelease passed the raw five-case comparison, but needs a newer toolchain. Pin the earlier upstream merge a40334179123949fbeef1cdc7557539c06cd187b of PR #8983, which introduces the actual parser range correction and requires Rust 1.99.0. Keep Rust 1.99.1, the selected 79 identical stdlib blobs, BigInt 0.12.0, exact Ruff 0.16.10 family, unchanged Forge Step0040 and all strict assertions. Fix the test fixture's own stdout dependency. No custom diagnostic inference or monkey patch. Qualify native runtime before using in a development-only Remote preview. WASM remains separate.

Result: 46908688816 passed the entire Linux native runtime gate at 6f92d9a707adcdb7b1d636072eadffe4e82152fb. All seven Rust tests, all 11 model references and both five-case diagnostics contracts passed. The pinned development revision is accepted for the experimental Native consumer, not yet WASM or production release.

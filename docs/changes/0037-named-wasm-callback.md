# Change 0037 — Named EmbeddedConnector WASM callback (#79)

Introduced in [commit f3096c27](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/f3096c27). Original file: `named-wasm-callback.md`.

Implementation slice of #73; no new modeling API or CAD operation. Replace the numeric dispatch table in the guest and inverse mapping in the host with the native command name and JSON argument bytes already supplied by Forge DEV EmbeddedConnector. `forge_stage.call(name_ptr, name_len, args_ptr, args_len, out_ptr, out_capacity) -> i32` is a synchronous six-i32 core WASM import; no WIT/component change. The previous five-i32 import is deliberately incompatible and must be rejected before instantiation. Existing consumers remain pinned to their qualified versions.

Independently test transport bounds: name <=64 bytes, input <=4096, output 4096–65536, checked nonoverlapping ranges, exact UTF-8 ASCII command name (no normalization). Validate all ranges before host action. The existing typed fixture policy continues to enforce JSON schema, deadlines, transaction and fatal latch; no new permission or geometry-specific mode. Separate generic transport from that policy so the next slice can replace the fixture policy with an explicitly granted native adapter. Existing limits are qualification bounds, not a claim that every Forge model fits them.

Retain all 18 original WAT, nine fixed Python and 16 dynamic/parameter/hole cases; add seven name/range WAT negatives, obsolete ABI denial and independent transport unit tests. Run combined profile with exact locks and frozen source. No CAD, new publication authority, consumer pin, zero-import validation ABI or dependency change. This does not yet connect general Forge models to real MCP.

## Evidence

Exact head `ffe9ba1f8e9ea0ce9145ee487a4ec55ca12ed785`, Linux combined [47302261061](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47302261061), job 144936560366, artifact 15824383385: 56 controller tests, two independent named transport units, all 25 WAT cases (18 retained + seven new), nine fixed Python and 16 dynamic/parameter/hole cases passed. Obsolete numeric ABI rejected. Existing fixture policies and no general publication unchanged. Restore routine fast selection; no code or lock change after acceptance.

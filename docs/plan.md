# Development plan

| Step | Scope | Acceptance |
| --- | --- | --- |
| 0001A | Generic CI and build controller, exact plugin source inventory | Linux fast tests, no interpreter compile |
| 0001B | Portable runtime crate, minimal RustPython and same frozen stdlib | Linux native runtime tests, shared source/IR/log/diagnostics and stub host |
| 0001C | WASM build and plugin adapter | Preserve fixed-fixture sandbox, existing 39-case host gate and rollback |
| 0001D | Native Remote adapter | Same crate/source/IR, actual CAD and desktop qualification |
| 0001E | Release | Explicit native and WASM qualification, versioned consumer pins |

Do not start a cross-platform gate until Linux succeeds. Known source-location failure is tracked separately and remains strict. No production release or consumer migration has been authorized yet.

Step0001A: fast gate passed twice (46897411687, 46897816003), Linux only. Verified Cargo.lock committed; normal builds cannot generate a new lock. Next: isolated 0001B native interpreter gate. No WASM/Remote/plugin qualification claimed.

0001B current: common Native interpreter, IR, parameter, output and scripted host execution/denial passed in 46900353902. Strict diagnostics still fails. Investigate pinned upstream fixes using the separate diagnostics profile; do not treat that result as a green runtime gate. Next, decide a compatible shared interpreter upgrade/backport before qualifying WASM and consumer adapters.

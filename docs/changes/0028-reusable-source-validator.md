# Change 0028 — Reusable bounded source validator (#55)

Introduced in [commit 382e0190](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/382e0190). Original file: `reusable-source-validator.md`.

Stacked on the Step0077 syntax-only gate #57. Extract the existing dynamic
source host from the experimental qualification executable into the existing
forge-wasmtime-probe library as SourceValidator. Consumers receive a blocking,
serial, version-bound validator constructed from trusted package guest bytes;
check_syntax and evaluate_ir are distinct explicit operations. Do not expose
arbitrary module selection, WASI, native fallback, file/CAD capabilities or
callbacks. Source bytes only, no filename or host path parameter.

Share the existing fuel, memory, stack, timeout and store/watchdog policy
with the fixed host; exact six-export/zero-import guest ABI unchanged.
Compile once, fresh store/instance on each invocation, exclusive mutable
access to avoid cross-request epoch interference, 32 MiB host worker stack
even when callers use the platform default. The consumer must still call
from a non-UI worker and verify its packaged module identity. A trap is a host
error, a guest diagnostic is a result, neither implies CAD built. No runtime
or consumer lock changes. The guest bytes and policy are unchanged.

Run the actual 57 S77 IR and ten syntax inputs through the public adapter;
retain low-level ABI denials, resource loop/fresh-store recovery and all
capability checks. Add explicit public source size denial and wrong ABI
tests. Qualify with the full Wasmtime profile before consumer integration;
no production authorization, no editor/MCP integration in this slice.

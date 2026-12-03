# Fixed Forge Python staging callback (#41)

Refs #8/#39/#37. Separate experimental feature on the existing locked wasm32 guest, Linux-only profile. The usual zero-import fixture guest remains the default. Only bundled fixed sources are selectable by index. Register _forge_host.call under the explicit staged-callback feature and reuse the exact Wasmtime callback and BoxTransaction policy already qualified by #40. Unknown command IDs are sent to the host so caught Python errors cannot clear the fatal latch. The negative ABI status is intentionally generic; the host retains the authoritative typed failure. No runtime or consumer API change, new dependency or lock modification.

Actual unchanged Forge runner and EmbeddedConnector execute a literal named 60 x 40 x 10 Box; synthetic peer returns the normalized fixture replies. Independently assert attempted/admitted/delivered counts, Python result, diagnostic codes and host permit state. Nine fixed Python cases include successful build, simulated host failure, caught unknown/duplicate/excess/retry denial, forged success, syntax failure and fresh recovery; all eighteen WAT regressions must also pass. Existing memory/fuel/epoch/stack/output limits retained. No actual CAD, arbitrary Python, real callback I/O deadlines, saved file evidence or production authorization. No consumer pin or preview change.

Candidate only.

Initial run 47086158751: guest/host compiled, all 18 WAT cases passed, first actual Python Forge execution trapped in RustPython codegen. Existing Display-only error conversion omitted the underlying typed trap, so record full cause, typed trap, remaining fuel, callback counters and elapsed time before any resource-limit change. Re-run the same limits and fixtures. No qualification claim.

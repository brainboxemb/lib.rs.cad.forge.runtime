# Change 0007 — Capability-isolated Forge sandbox: feasibility gate (#8)


Status: design investigation only; updated to the qualified Step0056 baseline. No untrusted source is authorized by this document. Current Remote pin and trusted native contract remain unchanged.

## Verified baseline

- Shared runtime dev `28d0d5b78420bfc31dd6319f6dfb4d4b76e65d62`: Forge DEV Step0056 snapshot, 149 source files, 32 independent IR parity fixtures, RustPython git a38bf3b54f78e3346f5a64e8b1201caeea4cc14b (0.6.1). Linux and Windows qualification 47054815474 (Linux and Windows). Native compile and execute both evaluate model source; the native worker and isolated VM settings are not an OS security boundary.
- Current shared `src/interpreter.rs` deliberately rejects wasm32. Its native host callback returns typed authorization/command failures; consumer owns transaction. Do not remove the wasm32 guard merely to compile.
- SolidCraft plugin baseline at brainboxemb/tool.cad.forge.plugin dev: the fixed-source RustPython 0.5.0 probe was qualified across three hosts (46828163493). It uses wasm32-unknown-unknown, frozen imports, a fixed hash seed, and a getrandom/aHash compatibility workaround. This evidence does not establish safety for arbitrary Python or compatibility with our pinned 0.6.1 runtime.
- SolidCraft v0.53.0 `crates/craft-plugin-wasm/Cargo.toml` declares Wasmtime 48.0.8; `src/native.rs` has fuel, StoreLimits, deadline, host call/byte ceilings and capability-specific linkers. Reuse its architectural approach, not the broad plugin interface or its granted capabilities. Exact engine dependency and lock must be chosen and qualified explicitly for Remote.

## Execution boundary

Prefer one shared portable interpreter/Forge guest with two adapters: a small standalone component runner for Remote, and a SolidCraft WIT adapter if the plugin supports the same guest. Guest sees only a source string, document URI, bounded request, and explicit minimal host callbacks. No WASI linker, preopened directories, raw filesystem, network, process, environment, clock, native library, or unrestricted CAD connector. A per-instance unpredictable hash seed supplied by a trusted host is a possible minimal bootstrap capability; prove that RustPython and all dependencies initialize without ambient entropy. Do not use the fixed probe seed for arbitrary input. Review all imports and reject unexpected imports before instantiation.

The existing Step0056 `Forge.load_model(source, filename=...)` produces ModelIR; `ModelIR.to_dict()` is documented as inspection data and there is no corresponding from_dict on the root type. `Forge.execute(model)` expects typed ModelIR. Therefore do NOT assume the current inspection JSON is a safe reconstructible execution format. Investigate round-trip schema, bounded decoder, stable owner-local references and parameter semantics with Forge DEV before choosing compile-only guest + trusted replay. Until a genuine typed validation/replay contract exists, the feasible alternative is execute inside the isolated guest with a narrowly typed CAD callback. Both modes must be isolated. Never regenerate Python from guest JSON and evaluate it on the host.

Keep actual SolidCraft CLI and staging, document revision verification and publication in the trusted native adapter. A guest cannot select CLI, target, save path, credentials or allow-path. Replace current prefix authorization with a reviewed exact command/schema policy, bounded request/response sizes, command-specific semantic limits and cumulative host-call budgets. A host timeout must terminate or quarantine the staging process and prohibit publication; a WASM instruction budget alone cannot interrupt a blocking native callback. Fresh guest/store per run; no shared mutable user state, no unsafe native fallback.

## Bounded implementation milestones

1. **Import and bootstrap spike**, separate experimental crate/lock and build profile: compile minimal pinned RustPython 0.6.1 wasm32 guest, no WASI imports. Record actual import/export inventory, exact toolchain, dependency changes and executable hashes. Run fixed trusted fixtures only; verify real random-seed strategy, not an unconditional deterministic entropy patch. Do not alter native runtime or consumer pins.
2. **Portable shared guest**: freeze the exact Step0056 inventory and stdlib patches; strict diagnostics, 32 CPython IR comparisons, Unicode, parameters and new slot features. Compare against qualified native results; prove the actual host engine can instantiate without ambient imports. No untrusted execution until negative gate passes.
3. **Resource/capability boundary**: explicit memory/page/table/instance/stack caps, fuel and independent wall-clock watchdog, bounded input/output and result decoding, host-call count/bytes/deadline. Test infinite loops, allocations, recursion, oversized output and host callback exhaustion. Limits determined from measurements on ordinary models, not weakened to pass an attack fixture. No claims of universal sandbox security.
4. **Negative and native CAD gates**: controlled canaries for file read/write, environment, network, process, native libraries and forbidden commands; verify no side effects. Exact allowed schema tests, staged success and rollback with independent geometry measurements. Fail closed on missing engine, quota exhaustion, malformed guest result, denied host call or timeout. Preserve previous design; no automatic retry.
5. **Consumer acceptance**: Linux and Windows independent runtime qualification, actual Remote native desktop acceptance, then plugin WIT qualification on its own approved track. No release or MCP run capability until all relevant gates pass. Incoming MCP read-only discovery may be developed separately but must not execute source.

## Explicit non-goals

No changes to the currently qualified native interpreter, Forge upstream, production lock, existing preview, plugin repo or user permissions in this design slice. Do not add a Wasmtime dependency until the first spike's dependency and build isolation are reviewed; keep current core/fast lanes light. No security assurance from fixed-source probe or Python import restrictions alone.

## Sources inspected

- Shared runtime `src/interpreter.rs`, `src/contract.rs`, `python/_forge_runtime/runner.py` at `28d0d5b78420bfc31dd6319f6dfb4d4b76e65d62`.
- Forge DEV `step0056/src/forge/ir/model.py` at a19f64cadac20eaa687d1d0094aa9c4fb2308638; ModelIR still exposes inspection serialization only.
- Plugin `probe/Cargo.toml`, `probe/src/lib.rs`, `docs/handoff.md` on dev (fixed-source qualification).
- SolidCraft `crates/craft-plugin-wasm/Cargo.toml`, `src/native.rs` at tag v0.53.0.

## Host-authoritative failure and publication (Step0056 review)

The native `runner.py` currently returns guest-computed `ok`, body names, volumes and call count. For untrusted source these are untrusted observations, even if the WASM engine itself is isolated. The trusted adapter must independently verify a successful staging transaction and reopen/measure the saved design; never grant publication based on guest JSON or a guest-controlled success flag. A denied capability, exceeded quota, timeout or malformed request latches a fatal host-side state even if Python catches the exception and subsequently returns success. No further CAD mutation or publication is permitted after that state. Track the host's own successful-call count and cumulative byte budget; enforce bounds before JSON allocation/decoding and do not accept guest-selected limits. The guest cannot invoke document open/save, parameter edits of an existing document, or desktop selection. Staged parameter editing remains a separate trusted semantic operation; it does not execute Python.

For the first spike, retain native `interpreter.rs` wasm32 guard. Build a separate experimental guest crate with the same pinned upstream VM and compiler feature selection; record exact imports before any host invocation. Do not copy the plugin's fixed hash seed workaround into the general runtime. A fixed trusted bootstrap probe may use deterministic input only if clearly labeled and incapable of accepting arbitrary user source. Separate tests for host denial caught by guest, forged success, malformed/oversize result, and host callback timeout must assert no saved/publication side effects. These are design criteria, not implemented tests or qualification.

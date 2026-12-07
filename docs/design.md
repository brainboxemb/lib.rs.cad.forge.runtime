# Forge Runtime design

Status: Change 0064 supersedes the earlier CAD-specific policy direction. [Consumer API](api.md) and [observability](observability.md) are the implementation contract; ABI 3 is the existing consumer execution ABI (Changes 0079/0080); Change 0084 introduces the explicitly selected unified ABI 4 candidate; fixed fixtures and internal staged policy tests are independent qualification, not alternate product execution routes. No production authorization. Detailed design and source audit: [Change 0039](changes/0039-generic-wasm-runtime-architecture.md).

## Purpose
Run one pinned CBPF modeling implementation through embedded RustPython. The runtime is not a CAD kernel. CBPF owns Python modeling semantics and backend translation; CAD geometry remains in the external CAD engine.

```text
ForgeScript (human or Assistant)
  -> RustPython + frozen CBPF/Forge snapshot
  -> Forge IR
  -> Forge backend / EmbeddedConnector
  -> bounded named host command
  -> consumer-owned authorization / transaction adapter
  -> native CAD engine
```

## Current implementation

A single Cargo workspace owns the root contract, guest and host. Native dev/test, guest and host profiles retain their previously qualified codegen settings; all use the standard target/ directory and one committed lock. Root workspace.package and workspace.dependencies own common version and dependency metadata. Package names remain transitional until consumer migration.

| Module | Responsibility |
| --- | --- |
| src/contract.rs | Transport-neutral Request, Host, errors |
| src/project_source.rs | Bounded immutable source manifest, shared by validation and execution |
| crates/forge-runtime-host/src/project_preprocessor.rs | Host-side static import analysis and authorized local source closure |
| python/_forge_runtime/project.py | Guest-side in-memory Python module lookup, without ambient host filesystem access |
| src/interpreter.rs | Native compile/evaluate/execute, trusted source only |
| python/_forge_runtime | Forge model runner and bounded output |
| runtime/sources.json | Immutable Forge/stdlib source inventory |
| crates/forge-runtime-guest | Reusable WASM source-input guest by default; opt-in fixed fixture qualification under tests/qualification |
| crates/forge-runtime-host | Reusable Wasmtime host, validation and opt-in compatibility worker; qualification targets in tests/qualification |
| src/staged_*.rs | Shared strict JSON/failure contract and legacy experimental fixture policy; not target geometry implementation |
| crates/forge-runtime-host/src/named_policy.rs | Generic experimental named grants, ownership transitions, quotas and deadlines |
| crates/forge-runtime-host/contracts | Reviewed version-bound command grant data, checked against exact native schema evidence |

Syntax checking compiles without executing authored code. IR validation evaluates model source in a bounded zero-import guest for the legacy interface, or the same compiled execution module with separate IR entry and sticky deny-only import for ABI 4; neither can call CAD. CAD execution additionally requires explicit host command capabilities and transaction authorization. Guest/host transport validates memory, encoding, size and errors; consumer validates authorization and owns session, rollback and publication; the native CAD tool validates command content. Runtime does not mirror native schemas. Native execution is not a sandbox.

## Consumers

Remote fetches an exact runtime revision into .deps/forge-runtime, prepares frozen sources, links the interpreter feature, and the prior S117 package has a separate validation worker from the same pin. Remote #279 replaces the worker with direct linkage; Change 0084 then enables one shared guest and compiled Runtime after consumer migration. See [Remote Cargo manifest](https://github.com/brainboxemb/tool.cad.forge.remote/blob/dev/Cargo.toml) and [runtime dependency build helper](https://github.com/brainboxemb/tool.cad.forge.remote/blob/dev/modules/ci/src/buildctl/runtime_dependency.py). The plugin has an older independent WASM/WIT implementation; shared version parity is pending.

The reusable Wasmtime host and root contract are now independently qualified as ordinary Cargo Git/rev source dependencies on Linux and Windows, with a separately prepared trusted guest and no worker or native fallback. That validates the isolated source-consumer interface, not actual Remote/plugin CAD migration or release authorization. Target: one reusable Rust Wasmtime host library (static linking is sufficient for logical modularity), shared guest source and version identity, Remote MCP adapter and plugin WIT adapter. Direct linking versus separate process is a containment decision, not a modeling feature. Keep fixture and geometry verification in tests. See [Change 0037](changes/0037-named-wasm-callback.md) and [Change 0038](changes/0038-validation-guest-preparation.md).

## Historical staged execution (Changes 0062/0063 — superseded)

The named experimental route uses SourcePythonHost::run_named with a trusted NamedPeer, not a second VM, guest or ABI. The policy approves named commands and supplies CommandEffect for normalization of actual native results. Shape-specific geometry formulas belong to qualification. The reviewed SolidCraft 0.54.1 registry currently grants literal new Box/Sphere and complete measurement of owned bodies; unknown commands, expressions and mutation are denied. Synthetic qualification does not prove a real CAD adapter, verified reopen, rollback, general sandbox or publication. See [Change 0062](changes/0062-generic-staged-callback.md).

Change 0063 adds a shared `staged_length` contract independent of Box geometry, and `CreateParameter` to the named effect vocabulary. Direct confirmed positive mm references are retained in center-based Box dimensions and Sphere radius; point coordinates stay literal. Declarations must precede bodies; no arithmetic expressions or parameter mutation. Quotas: 16 parameters, 8 bodies, 25 calls total; existing deadline/byte limits remain. Consumer must validate real acknowledgment and association, not infer them from the guest. See [Change 0063](changes/0063-named-length-parameters.md).

## Leading consumer contract

The public runtime interface is backend-neutral. Forge's existing Python backend selection is a guest concern (currently only SolidCraft execution guest is supported); no CAD tool names, schema mirror or geometry types enter the regular Rust callback API. Existing policies and fixture modes are compatibility-only, removed after consumer migration. See [Change 0064](changes/0064-consumer-contract.md), [API](api.md) and [observability](observability.md).

Change 0067 adds a trusted consumer-selected request ceiling of 4096–16384 bytes through the additive Runtime loader. The existing wire signature, guest source, default/legacy cap, reply and aggregate quotas, deadlines and consumer-owned authorization remain unchanged. See [Change 0067](changes/0067-request-limit.md).

Change 0069 adds a negotiated execution ABI 2 (one existing generic callback import, one extra trusted configure export) with default 256 KiB request / 4 MiB JSON reply and reusable per-store buffer. ABI 1 compatibility remains one source implementation, not a second CAD backend. Full image/export bytes for host consumers stay in consumer-owned scoped artifacts when appropriate; Runtime performs no image or CAD-specific processing. See [Change 0069](changes/0069-large-payload.md).

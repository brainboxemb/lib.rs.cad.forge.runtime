# Generic WASM runtime architecture (#73)

Status: proposed for maintainer review; design only, no execution grant or implementation change.
Companion: brainboxemb/tool.cad.forge.remote#157.

## Intent

The authored artifact is a ForgeScript Python document, independent of author
or UI. A single pinned Forge DEV implementation supplies modeling semantics.
Both Remote and the SolidCraft plugin consume the same portable runtime
source, frozen Forge and stdlib inventory, and runtime result contract.
Native Python is temporary trusted-only compatibility. Do not develop
a separate modeling API, CAD engine or production execution route.

## Actual source audit

| Source (current dev unless stated) | Responsibility and evidence |
| --- | --- |
| python/_forge_runtime/runner.py | Forge.load_model creates IR; SolidCraftBackend with EmbeddedConnector(call) executes the model and measures results. |
| src/contract.rs | Existing transport-neutral Host::call(command: &str, params: Value) -> Result<Value, HostError>; consumer owns permission and transaction boundaries. |
| src/interpreter.rs | Native Python bridge already decodes arbitrary named commands to Host::call and preserves permission vs command failure. Trusted only. |
| experiments/wasm-forge-fixtures/src/staged_guest.rs | Hard-coded IDs 1–4 for solid.box, inspect.measure, parameters.add, solid.hole. |
| experiments/wasmtime-probe/src/staging.rs | Inverse command ID map; typed StagePeer; separate literal, length-parameter and top-hole entry points. |
| src/staged_box.rs, staged_parameters.rs, staged_holes.rs | Model-specific policy, expected numeric geometry and sequencing. Experimental, not general execution architecture. |
| experiments/wasmtime-probe/src/source_input.rs | SourceValidator already reusable: check_syntax, evaluate_ir, one compiled zero-import module and fresh bounded stores. Qualification harness currently in the same file. |
| experiments/wasmtime-probe/src/bin/validation_worker.rs | Temporary standalone validation executable, separate from root runtime crate to avoid consumer lock change (Runtime #59). |
| Remote src/native.rs | Existing StagingHost implements generic named callback, but uses broad prefixes and exclusions for trusted local execution; not a safe untrusted capability policy. |
| Forge DEV change 0063 (default-branch commit 5c6e276a) | EmbeddedConnector is already designed to share native command callback semantics with WIT, no artificial MCP negotiation or duplicated model policy. |
| SolidCraft plugin docs/architecture.md | Target is single WASM component and host-owned command permissions and transactions. Exact current WIT/component sources still require verification. |

All existing successful Box, parameter and hole experiments are valuable
qualification evidence. Their limitations must not define the product's
modeling feature set.

## Proposed boundaries

```text
ForgeScript
    -> shared RustPython guest + frozen Forge
    -> existing Forge IR + SolidCraftBackend/EmbeddedConnector
    -> bounded generic named CAD callback
    -> host-owned capability policy
    -> consumer adapter (Remote MCP / plugin WIT)
    -> isolated CAD transaction / SolidCraft
```

- Runtime contract: request (source and logical identity), diagnostic/result
  contract, named command/structured argument/result and permission/error
  semantics. Keep the existing Host abstraction as a starting point; review
  mutability, cancellation and ownership instead of duplicating it.
- Guest: one frozen source/build inventory. Compile-only syntax does not
  execute authored code. IR validation evaluates authored source in the
  sandbox without CAD. Execute enables only granted CAD callbacks. Validation
  may retain a separate zero-import module variant if that preserves the
  stronger boundary; same source and pinned Forge, not a second runtime.
- Wasmtime host library: trusted module verification, resource limits,
  ABI/range/encoding checks, store lifecycle and callback mediation; no UI,
  subprocess discovery, MCP or shape-specific geometry. Compile once per
  compatible module/engine, fresh instance per request. Preserve serial epoch
  semantics or qualify an explicitly isolated concurrent design.
- Capability policy: version-bound explicit CAD operation inventory, argument
  and reply validation, quotas, document scope and state constraints. Do
  not trust guest-supplied policy/schema or use broad prefix allowlists.
  Modeling API YAML is not by itself a native command schema. Obtain
  authoritative backend command schemas for the exact supported host version;
  if unavailable or incomplete, curate reviewed explicit capabilities and
  fail closed. Operation-specific safety rules may be necessary (ownership,
  links, paths, references, side effects); do not encode plate geometry or
  hard-code a new transaction mode for each modeling primitive.
- Consumer adapters: own CAD session, deadlines including native writes/reads,
  staging and rollback, normalized host results, independent saved-file
  verification and explicit publication. Plugin host must enforce equivalent
  permissions/transactions using its actual WIT contract. A generic bridge is
  not unrestricted MCP access.
- Qualification: fixture-specific expected geometry belongs in tests, not
  in generic runtime. Preserve original analytic Box/hole evidence, topology,
  parameter identity and independent reopen checks. Runtime success and
  guest measurements never alone authorize publication.

## Proposed module and build structure

Keep the lightweight contract usable without Wasmtime or RustPython.
Move reusable production Wasmtime host modules out of the experimental
probe into the runtime repository's public library surface, with opt-in
features or a focused internal crate; exact Cargo structure is a migration
decision. The guest remains separately built for its WASM target. Move
qualification-only runners and fixture IO away from reusable validator
logic. Keep one version-controlled dependency graph per actual build
target and reconcile locks explicitly; do not silently update dependencies.
A Rust consumer can link the library statically. A separate executable
or DLL is not required for logical modularity. Host-native crash/resource
containment needs separate analysis before removing process isolation.

## Migration and independent gates

1. Extract SourceValidator, common policy and guest ABI checks into a
   reusable library without behavior changes. Retain the old worker as
   a temporary consumer during qualification. Test core contract and
   host library separately; no CAD or GUI needed.
2. Add generic bounded callback ABI in parallel with legacy probe, using
   reviewed schema/capability registry and a synthetic peer. Test malformed
   pointers/lengths/UTF-8/JSON, unknown/ungranted commands, malformed replies,
   fatal latch, resource/timeout limits, isolation and fresh recovery.
   A second permitted modeling command must use the same call mechanism,
   without adding another model-shaped host state machine.
3. Connect actual frozen Forge source to the generic route. Compare
   command traces against trusted native/independent fixtures for literal
   and symbolic Box, holes, sketch/extrude and booleans. A new approved
   command may require capability/schema entry and qualification, not a
   new transport implementation. Preserve exact existing fixture inventory.
4. Integrate with bounded real CAD adapter in Remote on Linux then Windows.
   Use actual independent geometry and reopen evidence, stale-document
   refusal, cleanup and native timeout tests. Keep production Run denied
   until publication contract is independently accepted.
5. Migrate plugin via actual version-matched WIT. Confirm equivalent
   security and command behavior; do not assert identical binary format
   (component vs core module) without proof. Retire experimental
   BoxTransaction/TopHole/parameter modes and numeric ID dispatch after
   parity; keep their test cases. Retire native trusted-only execution
   after the general WASM path is accepted.

## Open evidence / decisions

- Verify authoritative command-schema source for SolidCraft 0.54.1 and
  exact runtime Forge revision; the existing trusted native prefix allowlist
  is not sufficient. Determine which operations require explicit custom
  validators.
- Inspect current plugin WIT and source at an accessible immutable revision;
  the README and architectural contract were readable, candidate WIT paths
  were not. Do not claim plugin parity.
- Measure library-linked host size, compile/startup time, peak memory,
  failure recovery and crash/abort impact vs standalone worker. WASM
  does not protect the UI from a native Wasmtime process crash.
- Decide production crate and lock structure, callback wire envelope,
  permission registry format and whether process isolation is required
  only after those findings. No lock, pin, execution or publication
  changes in this proposal.

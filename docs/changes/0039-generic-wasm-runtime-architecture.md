# Change 0039 — Generic WASM runtime architecture (#73)

Introduced in [commit 049efb2a](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/049efb2a). Original file: `generic-wasm-runtime-architecture.md`.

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
| SolidCraft plugin docs/architecture.md | Target is single WASM component and host-owned command permissions and transactions. Actual pinned plugin candidate WIT and bridge inspected below; current production parity remains unqualified. |

All existing successful Box, parameter and hole experiments are valuable
qualification evidence. Their limitations must not define the product's
modeling feature set.

## Verified backend command contracts and plugin bridge

The existing CAD reference repository already contains exactly the required
backend-version evidence. No need to invent a new modeling contract.

Source: brainboxemb/tool.cad.reference main,
reference/solidcraft/versions/0.54.1/{SOURCE.md,DESCRIBE_SOURCE.json,commands.json,describe/}.
SolidCraft upstream c8cf30aafdb524964e11f46a48bc2ccd4009da0f, runtime v0.3.11,
CLI 0.54.1, two matching engine.describe reads, registry SHA-256
1883398767850a3cfd8c38bae09bff0e0b8bc5ab0efea8e1d418f2f71f79ea57.
1,028 registered commands; 963 typed input and 961 typed output schemas.
These are native metadata, not permission grants or geometry acceptance.

Directly inspected describe records:

| Command | Input/output schema | Consequence for policy |
| --- | --- | --- |
| solid.box | typed / typed | LengthExpr accepts numbers or expressions; one command covers literal and parametric cases. |
| parameters.add | typed / typed | expression or value, name/unit; references and ownership remain policy checks. |
| sketch.create | typed / typed | Existing schema covers plane/face placement. |
| solid.extrude | typed / typed | Existing schema covers multiple extrude forms. |
| inspect.measure | typed / typed | Output schema is not a complete normalized measurement/publication proof. |
| solid.hole | null / null | Registry has detailed parameter contract, but no typed schema. Deny until explicit reviewed supplemental schema/validator; do not make a new runtime geometry mode. |
| view.pick | typed / typed | Schema includes pixel/cloud inputs; scope to approved world rays and staged bodies. |
| component.insert_design | typed / typed | Contains path/document inputs. Schema-valid is not necessarily allowed; keep denied in isolated model execution. |

Pin exact reference provenance and selected schema bytes by immutable
revision/hash before integration. Use the existing native schema as a
structural-validation input where complete. Add a separate, reviewed
capability manifest with allowed operations, stricter bounds and
reference/ownership/side-effect policy. Do not copy all 1,028 commands
into the runtime as executable functions or allow a command just because
its metadata exists. Missing schemas are explicit gaps, not permission
to pass arbitrary data. Supplemental validators must be narrowly scoped
and independently tested; native CAD retains geometry semantics.

Plugin contract verified at plugin PR #6 head
eb252fd20de12728c3e2a95645f8c8e239900ed3, plugin/wit/plugin.wit:
craft:plugin@0.2.0 defines commands.run(command: string, args: json)
-> result<json, plugin-error> and explicitly treats app command schemas as
data. probe/src/runtime.rs::_forge_host.call already invokes this named
bridge. The current candidate is older Forge S39 / SolidCraft 0.50.0, not
evidence of parity with current S77 / 0.54.1. The WIT world also exposes
other interfaces (files, storage, clock etc.); the Python bridge must not
expose ambient capabilities to authored scripts. The plugin host owns its
manifest/command permissions and transaction. Verify new-version actual
WIT/import and capability behavior separately.

The exact frozen Forge S77 connector was also inspected at
b54cb6c0c267fe2c4a6695e985156bc78d1f9f34,
step0077/src/forge/backend/solidcraft/embedded_connector.py
(blob 76fea7d8ae4f8df9b3a82071c2c46712036115b0).
It already forwards the actual command name and JSON parameters to an
injected callback; only normalizes replies, records trace, and maps
permission/command failure. Host owns document and rollback. Actual
command builders for Box, Hole, parameters, sketch, extrude and combine
already exist in the frozen Python package. They require no new Rust
modeling semantics. A source scan alone is not an authoritative allowlist;
collect actual native traces from existing Forge fixtures, then review
the corresponding capability/schema entries. Treat direct guest access
to the low-level callback as untrusted too; the host cannot assume a call
originated in a Forge translator.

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

## Modular preparation completed independently

- Runtime #76 merged into dev at ea55cf07: qualification-only fixture
  and evidence code moved out of SourceValidator; 57 dynamic source and
  ten syntax cases, existing ABI/resource/recovery gates green
  (47296452620). Public validation interface unchanged.
- Runtime #78 independently qualified Linux and Windows
  (47297551184): `validate_source(&mut SourceValidator, ValidationMode, &str)`
  is a reusable library function, worker delegates to it. Library and
  stdio framing tested separately, all 11 serial cases retained.
  Integration of #78 is separate from this design PR.
- Remote #160 merged at 260093eb: document command handler is headless,
  independently tested, actual Linux mcp-ui gate green (47296700462).

The library integration can therefore use a direct function call rather
than reimplementing the validation contract. Recommended next dependency
design: expose a single opt-in Wasmtime host feature of the shared
`forge-runtime` library (or a tightly scoped internal host crate if
target/lock evidence requires it); keep the current bare contract/fast
build independent of heavy features. Avoid a new crate per small
module. Reconcile exact Wasmtime/Cranelift dependency identities with
the Remote lock via an explicitly selected lock-bootstrap gate, not
an opportunistic Cargo update. The pinned guest is still compiled
for wasm32 separately; that is a different target, not a second
user-facing application. Generate verified guest bytes/identity once
per build and embed them in the linked host for the default portable
configuration. Retain the old worker until the direct integration and
native host containment comparison have passed. Do not select a final
process model solely from convenience or build time.

## Open evidence / decisions

- The 0.54.1 schema source and older plugin WIT candidate are verified above. Pin the exact reference revision and selected records, inventory the actual Forge-emitted commands, identify incomplete schemas and review explicit capability rules. Do not claim current plugin parity until a new qualified WIT consumer exists.
- Measure library-linked host size, compile/startup time, peak memory,
  failure recovery and crash/abort impact vs standalone worker. WASM
  does not protect the UI from a native Wasmtime process crash.
- Decide production crate and lock structure, callback wire envelope,
  permission registry format and whether process isolation is required
  only after those findings. No lock, pin, execution or publication
  changes in this proposal.

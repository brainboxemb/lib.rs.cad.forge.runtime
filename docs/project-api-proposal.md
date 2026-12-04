# Multi-file ForgeScript — proposed integration contract

Status: design review, not accepted public API. Refs #125, #134/#135, #140, Forge DEV #411 and Remote integration. Baseline: accepted Change 0069 dev dd9ad20239b697e15d268084d2f2542beb9bbb2c; Change 0070 precision integration must be accepted before project adoption. No source pin, permission or release change.

## Goals and non-goals

Run unchanged authored modular ForgeScript (editor or Assistant) using the same isolated runtime, compiler, frozen Forge and consumer-owned command handler as single-source scripts. The consumer supplies a complete immutable, authorized source snapshot. No ambient filesystem, network, host path lookup, dynamic external module resolver, new host imports, CAD-specific Rust behavior or automatic native fallback. Relative imports within included helper packages use Python semantics; relative imports from the entry itself remain deferred, since current Forge entry evaluation has an empty __package__. Do not flatten source or modify catalog models.

## Proposed public source contract

Retain the experimentally qualified shape: ProjectSource::new(entry_path: String, entry_source: String, modules: Vec<ProjectModule>) -> Result<ProjectSource, ProjectError>. ProjectModule variants Module {name, source}, Package {name, source}, Namespace {name}; namespace has no source. Accessors expose entry path/source, modules, decoded source bytes and canonical encoding. No arbitrary pointers or consumer-provided arbitrary wire JSON accepted as the normal public input.

Use normalized relative ASCII .py logical paths (not a promise of valid filesystem names on every OS) (entry <=1024 bytes), dotted ASCII module identifiers (<=256 bytes), case-insensitive duplicate name/file rejection, deterministic module paths, declared package/namespace parents, reject trusted frozen/native roots. Up to 64 modules including namespace metadata; 64 KiB aggregate decoded UTF-8 entry and helper sources; 512 KiB canonical wire cap. Sort module names and all object keys recursively so downstream serde_json preserve_order cannot change project identity. Guest independently decodes/reconstructs and requires exact canonical bytes; reject duplicate fields, alternate ordering, unknown fields, trailing bytes, malformed Unicode and invalid structure. Use logical document://project/ names, not host paths.

The current experiment compiles the same Rust contract source into root/guest/host crates, but root `src/lib.rs` keeps `project_source` private and only the host crate exports the type. Recommended initial adoption: preserve that single public owner (`forge_wasmtime_probe::project_source::{ProjectSource, ProjectModule, ProjectError}`), used directly by both Runtime and SourceValidator. Guest and root test builds share the private wire source; no new workspace dependency edge, no lock change. If another public adapter later needs the same Rust type, review a transport-neutral contract crate or root re-export separately; do not expose a second incompatible public type. This recommendation is for design approval, not authorization to change Cargo.lock.

## Proposed execution and validation ABI

Execution ABI 1: existing source execution only, legacy bounds.
Execution ABI 2 (Change 0069): existing source execution with negotiated reply capacity.
Execution ABI 3 (proposal): same ABI 2 export inventory plus forge_project_prepare and forge_project_run; same single forge_stage.call import. Exactly eight exports: memory, forge_fixed_result_len, forge_fixed_result_ptr, forge_source_prepare, forge_source_run, forge_transport_configure, forge_project_prepare, forge_project_run. No new import or command schema.

A separate zero-import validation guest family retains the existing source check/run ABI and adds project prepare/check/run as experimentally qualified. Identify validation versus execution by their exact export/import inventories and manifest family; do not identify a guest only by numeric ABI. Use explicit internal guest mode enum rather than combinations of booleans. Existing source-only callers remain unchanged. Reject mismatched guest/manifest hashes, imports, exports and ABI; build exact paired artifacts on trusted immutable revisions.

Candidate API (names from experiments): ProjectRunRequest { project: &ProjectSource, correlation_id: Option<&str> }; Runtime::run_project uses the same RunReport, CommandHandler and EventSink. Runtime::run still works on ABI 1, 2 and 3. ABI 1/2 project requests fail before dispatch; ABI 3 ordinary loader uses negotiated 256 KiB/4 MiB defaults and the same explicit transport configuration as ABI 2. SourceValidator adds supports_project_source(), check_project_syntax(&ProjectSource), evaluate_project_ir(&ProjectSource); existing methods unchanged. Both validation and execution use a fresh isolated store for each operation. Source/project input reservation is mutually exclusive and consumed on wrong mode, malformed input or reuse. ABI 3 configure once before either run; unconfigured project run rejected without dispatch. No change to deadline, fuel, memory, final result, aggregate/call or JSON depth quotas.

## Diagnostics and observability

The importer supplies only explicitly included logical filenames, supports ordinary circular imports and module identity during a run. Every run creates a fresh VM; new source under the same module name must take effect. Compile-only syntax check visits entry and each included source file in deterministic order without executing it; collect all diagnostics, including actual paths. Runtime helper location remains upstream Forge #411; use an explicit allowed logical filename set in Forge rather than patching vendored code, arbitrary traceback selection or reporting incorrect location as success.

Keep correlation/run IDs, failure latch and ordered events. Project run.started records canonical project SHA-256, wire bytes, decoded source bytes, module count and effective transport limits; no source/filenames captured by default. Existing single-source hash metadata unchanged. Only the trusted consumer owns CAD session, authorization, deadlines of native I/O, rollback and publication; success does not authorize publishing.

## Evidence already obtained

- Actual project validation and synthetic public execution (both OS): #134/#135, 47389434203, 47390694795, 47391659709.
- Both original S85 modular Center variants exact IR; binary64 decoder correction 47397909314; independent downstream preserve_order 47444507600.
- Expanded raw gate 47445749759: 20 root tests, 33 malformed guest cases and 3 reverse mode denials per OS.
- Lifecycle 47447308702: ordinary circular imports, fresh replacement helper, 3 ordered syntax diagnostics from separate files; retained raw negatives and exact Center IR on both OS.
- Current catalog exp 3085b6936e3dad14561feecf9783d128621f6148 uses Forge S87, not S85. Static explicit-import closure: Center 21,817 B, Edge 35,820 B, Edge Tube 44,967 B, Corner 42,541 B, Corner Tube 51,539 B. No actual S87 parity claim. Keep source quotas; a coordinated independently qualified Forge pin update is separate.

## Ordered adoption gates (after approval)

1. Accept Change 0070 and align project type ownership and final public naming; allocate next numbered change on current dev.
2. Port shared validated source/importer and zero-import validation guest from immutable experimental evidence, preserve single-source checks and actual raw negatives.
3. Combine negotiated ABI 2 with project input in one host lifecycle and guest buffer; exact ABI 1/2 compatibility and ABI 3 single/project request/reply, bounds, mismatched identities, missing config, one-use and fresh recovery.
4. Qualify generic public Cargo consumer and retained extended Linux/Windows gates; rerun both unchanged S85 modular IR cases, including external preserve_order; qualify exact permanent revision and guest pairing. Keep helper runtime diagnostic acceptance explicit; do not weaken that contract.
5. Coordinate Remote source snapshot ownership, editor diagnostics, actual native CAD, current catalog/Forge pin and complete image retrieval. Preserve plugin's independent WIT migration scope. No unapproved publication or release.

Approval requested for final public source type ownership, API naming and ABI 3 adoption. Experimental PRs are evidence, not merge candidates. Existing qualified ABI 1/2 revisions stay reachable.

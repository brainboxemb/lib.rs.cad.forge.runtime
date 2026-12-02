# Developer manual — Forge Runtime

## Responsibility and boundaries

This Rust crate embeds one exact RustPython/Forge implementation for consumers. Its public surface is defined in src/lib.rs and src/contract.rs: Request, Host, HostError, RuntimeError, MAX_SOURCE_BYTES and, with the interpreter feature, compile and execute. UI, MCP/WIT transport, permissions, transaction boundaries, worker process lifecycle and publication belong to the consumer. Native accepts trusted local source only and is not a security sandbox. WASM currently returns a not-qualified error; do not extend the plugin's fixed-fixture policy implicitly.

## Reproduce the pinned library

Use Git, CPython 3.12, Rust 1.99.1 and the relevant native toolchain. On Linux install libffi development headers if required by the native dependency toolchain. No CAD installation is needed for runtime tests. From a checkout at the exact intended commit:

```sh
python -m pip install -r requirements-build.txt
python modules/ci/run.py --dry-run
python modules/ci/run.py --profile fast
python modules/ci/run.py --profile runtime
```

Root ci.yml is durable policy; build.yml is selection only. The runtime profile validates the committed lock, obtains verified source blobs, applies the exact compatibility patches, generates independent CPython references, and runs the embedded interpreter tests. It does not patch Forge. To prepare only sources for an external consumer, use:

```sh
python modules/ci/run.py --profile fast --action prepare-forge
```

Keep runtime/sources.json (exact upstream commits, paths, blobs, sizes), patches/rustpython/portable.json and Cargo.lock under review. Do not silently refresh any of them. The previous qualified Linux interpreter is RustPython 0.6.1 development commit a40334179123949fbeef1cdc7557539c06cd187b. The new qualified upstream revision is a38bf3b54f78e3346f5a64e8b1201caeea4cc14b (Windows minimal host_env correction, plus three exact Windows codecs in the frozen inventory). Exact dependency pins in ci.yml. Frozen Python files are generated under src/frozen; do not commit generated files or substitute system Python for the embedded test.

## Consumer contract

Use an immutable qualified runtime checkout, enable feature interpreter in the consumer's Cargo dependency, prepare its frozen sources before compilation and validate the consumer lock against the runtime policy. The Remote preview qualification now pins 9ae31c56bcc7a5ff561f39621c04bdc9aa6b1840 (Linux and Windows runtime qualification run 46921703050). A newer commit is not automatically a qualified replacement.

Request.source is nonempty UTF-8 of at most 64 KiB; Request.filename is a stable nonempty identity of at most 1024 bytes with no NUL. The returned diagnostic uses that identity, which can be a document URI instead of a disk path.

Example compile-only call (the native consumer owns the worker stack and lifecycle):

```rust
use forge_runtime::{compile, Request};

fn main() -> Result<(), String> {
    let source = "from forge import Box\nmodel = Box(20, 10, 5)\n";
    let result = std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            compile(&Request {
                source,
                filename: "document://example/model.py",
            }).map_err(|error| error.0)
        })
        .map_err(|error| error.to_string())?
        .join()
        .map_err(|_| "Interpreter thread panicked".to_owned())??;
    println!("{result}");
    if result["ok"] != true {
        return Err("Model compilation failed; inspect diagnostic".into());
    }
    Ok(())
}
```

compile evaluates trusted model source and returns IR, not actual geometry. execute takes an Rc<dyn Host> created on the worker thread and returns model results based on the host. A Host implementation must authorize each command and distinguish HostError::PermissionDenied from HostError::CommandFailed. The runtime does not make authorization decisions or implement CAD rollback; never treat an arbitrary host callback as permission to mutate a real design. Do not use a scripted success peer for production CAD. The consumer must own timeouts, process cleanup and transaction/staging policy. The 32 MiB native worker stack is the tested adapter setting; stack/recursion safety checks remain enabled.

There are two failure layers: a Rust RuntimeError indicates a boundary/runtime failure; a returned JSON object with ok=false contains model-level diagnostic information. Check both. Keep bounded stdout/stderr log evidence distinct from the JSON protocol. On a model error, do not publish partial geometry. Do not infer native geometric acceptance from compile, a stub or a reference comparison.

## Qualification

| Profile | Purpose |
| --- | --- |
| plan | Python build/controller tests |
| fast | Locked core contract, no embedded interpreter |
| runtime | Frozen sources, CPython parity, embedded runtime and strict diagnostics |
| diagnostics | Linux official upstream comparison experiment; not the embedded gate |
| preview | Linux runtime first, then Windows runtime only |
| qualify | Linux runtime first, then Windows/macOS when explicitly required |

The strict native gate includes seven Rust tests (one contract unit and six interpreter tests), independent CPython parity for eleven pinned models, five raw AST location cases and five strict Forge error-location cases. See build/report.json, build/sources.json and build/ir-references.json. Keep per-run evidence. Actual geometry and desktop behavior are validated separately by the Remote/host adapter. WASM, plugin permissions, entropy and rollback require their own gates before a shared production release.

## Change workflow

Read AGENTS.md, docs/plan.md, docs/handoff.md and the applicable approved change. Use short-lived branches into dev, retain exact evidence, and keep main stable. CI structure is shared with Remote; keep generic GitHub actions free of application-specific logic. Do not merge a failing qualification or upgrade a consumer pin solely because documentation changed.

## Reproducible checkout

Use LF for tracked text files, including on Windows. The repository .gitattributes enforces this for fresh checkouts. Build input tests detect CRLF in the local sources that feed frozen Python and Cargo; do not normalize upstream downloaded blobs, whose exact Git hashes are verified.

## Independent platform builds

Actions → CI remains the normal configured qualification from build.yml. Actions → Build → Run workflow is independent: select a branch, platform (linux, windows, linux-windows, all), and compatible profile. Use preview for Windows or Linux+Windows, qualify for all. Every selected runner executes its own complete plan; no planning runner or Linux prerequisite. Unsupported combinations fail explicitly. The Build workflow cannot replace required CI checks.

For an open PR, explicitly adding a label also triggers the independent Build workflow once: build:linux follows build.yml on Linux; build:windows and build:linux-windows select preview; build:all selects qualify. Remove and re-add the label to request another build. Ordinary PR events still use CI, and independent builds never cancel CI. For a full qualification retain matching revision evidence for every required gate. Publication can be independent of compilation where applicable; no Pages publication is implemented here.

## Rust cache identity

The CI action creates a deterministic, isolated RUSTUP_HOME under the disposable runner temporary directory, installs the configured Rust compiler, and checks that no unrelated installed toolchain can influence the Rust cache key. Local builds and developer toolchains are unaffected. The cache still uses the normal compiler/host, lock and environment hashes. PR-ref scope remains separate; benchmark reuse on the same ref and after trusted default-branch cache warming. No dependency or consumer pin is changed.

2026-12-02 — Step0050 migration (#13): upstream PR #222 qualification 46965380798 succeeded at 41c7c59d4f12d28af8d0248572a056158b811223 and squash merged as b7524f72399ae7d02f68bcdf35bc7f2909fa038d. Verified identical src, examples and pyproject tree identities between candidate and merged revision. Inventory pins all 126 Python files and 21 fixture pairs (all 11 prior regression names plus 10 new representative models); stdlib/patches/lock unchanged. Linux and Windows runtime gates required; no consumer pin before both pass. Package identity forge-dev-step0050 0.1.0 is not a unique version without step and SHA.

2026-12-02 — Step0052 upgrade (#16): upstream full run 46978289179 success at 16b88fe6871864b7b30f18bf5593f3d8835a4ced; merged dev 969fad0ca5f11cc829a127287d462d1941abb0d4 has identical src/examples/pyproject trees. Pin all 126 Python files; preserve 21 prior reference cases and add seven native Hole, consumer plate, fillet and deferred face cases (28 pairs). Keep stdlib patches, RustPython and lock unchanged. Independent Linux/Windows qualification required before consumer migration.

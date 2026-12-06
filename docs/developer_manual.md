# Developer manual — Forge Runtime

## Local development (Windows and Linux)

Install Git, CPython 3.12, Rustup and the platform C/C++ linker. Windows: Visual Studio Build Tools with Desktop development with C++ and Windows SDK; use PowerShell or Developer PowerShell. Linux: compiler/linker and libffi development headers as needed. Node.js is needed for additional Node WASM fixture profiles, not basic native tests. Internet access is needed for initial toolchain, dependencies and verified source acquisition.

```sh
git clone https://github.com/brainboxemb/lib.rs.cad.forge.runtime.git
cd lib.rs.cad.forge.runtime
git switch dev
python -m pip install -r requirements-build.txt
rustup show
python modules/ci/run.py --dry-run
python modules/ci/run.py --profile fast
```

On Windows use `py -3.12` in place of `python` if necessary. On Linux use `python3.12` or activate a Python 3.12 virtual environment. For stable development select main; for exact reproduction checkout an immutable qualified SHA. The Rust toolchain file selects 1.99.1. Do not change lockfiles to fix a local failure.

## Python infrastructure

The four owners in [modules](../modules/README.md) have their own source, tests, metadata and dependencies. Install the local editable packages through `requirements-build.txt`; do not run standalone scripts from arbitrary directories. From the repository root, `python -m buildctl.checks --module build` runs only the build module tests, and `python -m buildctl.checks --style` checks tooling. The checkout launcher remains available for pinned consumer use and does not require installing these editable packages into a consumer environment. Frozen/generated Python, embedded runtime code and source-location probes are not rewritten by the tooling formatter.

## Test profiles

| Command (after python modules/ci/run.py) | Scope |
| --- | --- |
| --profile plan | Product and module-owned Python unit tests |
| --profile python-style | Python unit tests and maintained tooling Ruff lint/format checks |
| --profile fast | Python tests, lint/format and light Rust contract tests |
| --profile runtime | Frozen sources, independent CPython references, native interpreter and diagnostics |
| --profile validation-worker-platform | Local WASM guest and packaged worker, including real serial validation cases |
| --profile wasmtime-source-input | Bounded source/IR and syntax-only qualification, Linux gate |
| --profile extended | Broad development qualification; CI matrix may select platform-specific profiles |

The local launcher runs on the current PC, not all CI matrix platforms. No CAD installation is needed for these isolated gates. See build/report.json, build/sources.json, build/ir-references.json and build/validation-worker/manifest.json (after corresponding builds). The validation worker package is under build/validation-worker/ (Windows .exe). A first interpreter/Wasmtime compile can be expensive; subsequent builds reuse Cargo targets and verified source caches.

For a lightweight core test directly: `cargo test --locked --no-default-features --lib`. For interpreter work first prepare frozen sources and references using the controller's runtime profile. To prepare only sources: `python modules/ci/run.py --profile fast --action prepare-forge`.

## Standard Cargo commands

Use the root workspace's default member for the lightweight Rust contract. Build the target-specific guest via source preparation; do not run a blanket native `cargo test --workspace` because the guest is intentionally WASM-only.

| Command | Scope |
| --- | --- |
| `cargo test --locked -p forge-runtime --lib --no-default-features` | Core contract tests |
| `cargo test --locked -p forge-wasmtime-probe --profile host --lib` | Reusable host tests |
| `cargo build --locked -p forge-wasmtime-probe --profile host --lib` | Host library only |
| `python modules/ci/run.py --profile validation-guest` | Verify sources, build and restrict guest ABI |
| `python modules/ci/run.py --profile fast` | Fast controller and Rust tests (same as CI) |

Use Cargo's normal target/ reuse. Guest source-input is the default ABI, with historical fixed-fixtures explicitly opt-in. The two guest modes are mutually exclusive; do not build all guest features together. Guest and host retain distinct named codegen profiles; no standalone nested Cargo target directories. Version/dependency pins are centralized in root Cargo.toml and Cargo.lock.

## Run the standalone examples

From the repository root, with dependencies installed:

```sh
python modules/ci/run.py --profile local-examples-platform
```

This builds and tests both examples. The native example explicitly accepts only trusted local scripts:

```sh
python modules/ci/run.py --profile fast --action prepare-forge
cargo run --locked --features interpreter --example compile -- --trusted-local examples/box.py
```

For direct isolated WASM syntax or model/IR validation, prepare the locally trusted guest once per runtime/source change (not for every model edit):

```sh
python modules/ci/run.py --profile validation-guest
cargo run --locked -p forge-wasmtime-probe --profile host --example validate -- --trusted-guest build/forge_source_input.wasm --syntax examples/box.py
cargo run --locked -p forge-wasmtime-probe --profile host --example validate -- --trusted-guest build/forge_source_input.wasm --model examples/box.py
```

The workspace uses one standard target/ directory. The explicit host profile matches the build controller and example qualification; use it for consistent codegen and dependency reuse. On subsequent model edits reuse the existing trusted guest and run only the desired Cargo example. Do not delete the Cargo target or verified source cache as routine development practice.

The Rust example calls SourceValidator directly; no validation worker process or CAD is needed. Use only a guest built from the intended trusted checkout; the smoke gate checks its SHA-256 against build/validation-guest.json. Both examples print JSON; 0 means success, 1 means model/syntax invalid, 2 means input or runtime boundary failure. Replace examples/box.py with a local model. Native is not safe for untrusted scripts; use isolated WASM for authored-source validation. The WASM example links the current reusable host crate (transitional public package name), not the future production host surface. See build/local-examples.json for smoke evidence.

## Native library example (trusted source only)

`compile` evaluates model-definition Python; it is not a syntax-only check or security sandbox. The following is a minimal illustrative consumer call. The actual file-input example is examples/compile.rs.

Example compile-only call (the native consumer owns the worker stack and lifecycle):

```rust
use forge_runtime::{compile, Request};

fn main() -> Result<(), String> {
    let source = "from cbpf import Box\nmodel = Box(20, 10, 5)\n";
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


## WASM validation and actual CAD

The experimental validation worker receives JSON lines. After building it, run in PowerShell:

```powershell
'{"request_id":1,"mode":"syntax","source":"from cbpf import Box\nmodel = Box(20,10,5)\n"}' | .\build\validation-worker\forge-validation-worker.exe
```

Use mode model for isolated IR/model validation. Linux: pipe the same JSON line with printf '%s\n' into ./build/validation-worker/forge-validation-worker. Expect an identity handshake and a result with syntax_valid or model_valid respectively. The worker does not create actual geometry. Generic actual CAD execution, direct library linking and plugin migration have independent acceptance gates. See [design](design.md).

## Troubleshooting

- Confirm Python/Rust versions and the MSVC linker or Linux native tools.
- Keep tracked files LF; do not normalize upstream downloaded blobs.
- Read build/report.json and action logs before changing dependencies. Source hash mismatch is a hard failure; retry transient transport errors only.
- For a consumer checkout, prepare the exact frozen source inventory and verify its lock pins. Do not use a different local Python installation in place of RustPython.
- CI profiles and platform selectors are defined in ci.yml; build.yml selects one. Use the independent Build workflow only when explicitly requesting platform qualification.

## Build performance

See [CI performance](ci_performance.md) for measured build times, advisory budgets and cache behavior. Keep the default fast profile and inspect the timing summary before broadening a build.

## Development workflow

Read [AGENTS.md](../AGENTS.md), [plan](plan.md) and [handoff](handoff.md). Open an issue, number its applicable change, work on a short-lived branch, qualify then squash to dev. Promote qualified dev to main with a merge commit; release is a separate decision.

## Independent Cargo consumer

For the release-candidate source-consumption smoke gate run `python modules/ci/run.py --profile git-consumer-platform` on your current OS. It prepares the exact trusted WASM guest and uses Cargo's ordinary Git dependency resolution in a temporary independent project. The examples are [validation](../examples/git_consumer/main.rs) and [execution](../examples/git_consumer/execution.rs). It does not prepare a frozen interpreter in the consumer or launch a worker. The report build/git-consumer.json contains the exact guest/lock identity, three validation and nine execution cases and actual Cargo-reported member library, dependency and executable sizes. These logical file sizes are not the compressed build cache or linked-size attribution. See [release policy](release_policy.md) for the eventual tag/rev syntax and limitations.

## Forge source inventory maintenance

The canonical upstream repository is [CBPF](https://github.com/brainboxemb/lib.py.cad.cbpf), formerly Forge DEV. The S107 candidate uses `src/cbpf`, `examples` and `tests`. Historical snapshots retain `src/forge`. The inventory controller identifies the current namespace and requires an explicit snapshot for a namespace transition; `--package forge` and `--package cbpf` are the only supported package choices. Select an accepted snapshot tag; the tool resolves and verifies its full commit, never a moving branch. An explicit revision remains supported. `--apply` prepares only the source, replay and license metadata for review; it does not commit, promote, or release. Changed independent expectations or recorded traces require separate review. Namespace transitions are not automatic. To verify the current source, replay and license inventory against the exact upstream snapshot use `python modules/ci/run.py --profile forge-inventory`. For an explicitly selected new snapshot, from the repository root with build dependencies installed:

```sh
python -m buildctl.refresh_forge --step step0107
# Explicitly prepare a same-namespace update in a clean checkout:
python -m buildctl.refresh_forge --step step0107 --apply
```

The same command works on PowerShell after installing the local packages from requirements-build.txt. The new example arguments are only appropriate when those targets do not already exist. The maintenance action checks the exact tag and produces candidate/review JSON in build; it never replaces runtime/sources.json. Review package/fixture delta, exact pin, UNKNOWN license record and all required runtime/consumer qualification together. Do not fetch a moving dev branch or construct source paths from the step label.

## Experimental named staged execution

On Linux run `python modules/ci/run.py --profile wasmtime-staged-combined` to qualify the real source guest with the synthetic CAD peer and retained legacy staged cases. See build/cad-capability-verification.json and build/staged-source-verification.json for exact schema and source evidence. The reusable `staged-abi` host feature exposes `SourcePythonHost::run_named`, `NamedPeer`, `BackendIdentity`, `NamedCommand` and `CommandEffect`. A trusted consumer must use a private empty stage, verify backend identity, enforce transport deadlines, normalize real native results and discard failures. Do not equate this experimental API with real geometry acceptance or publication permission. See [Change 0062](changes/0062-generic-staged-callback.md).

The named staged combined gate now also checks one shared direct length reference across multiple primitives and negative acknowledgment/reference cases. The new `CreateParameter` effect preserves native symbolic names; it does not permit arbitrary expressions, mutation or production publication. See [Change 0063](changes/0063-named-length-parameters.md) for updated quotas and consumer obligations.

## Public execution consumer

Read [API](api.md) and [observability](observability.md). The regular host feature is `execution`, not `staged-abi`. Prepare and qualify the exact Cargo consumer and matching guest with `python modules/ci/run.py --profile git-consumer` (the local launcher checks its own platform). The action builds `build/forge_execution.wasm`, `build/execution-guest.json` and the zero-import validation guest separately, then builds an independent ordinary Git/rev Cargo application using the existing lock identities. ABI 3 is the only supported product execution ABI; historical versions remain on their exact release revisions. No compatibility worker is required. `build/execution-consumer.json` contains observed event traces and status evidence; `build/git-consumer.json` records actual dependency/guest identity. To prepare only execution guest: `python modules/ci/run.py --profile fast --action execution-guest-build`. Use the 32 MiB native worker stack and immutable qualified checkout; no consumer pin change until the exact gate passes. Real CAD is the consumer's separate acceptance responsibility.


## CI and promotion: one qualification per exact source

Normal work branches use the selected profile in build.yml (normally fast); a durable dev push executes the full ci.yml extended_profile on its configured platforms (Remote: assistant-preview / assistant-preview-win; Runtime: extended / validation-worker-extended-platform). Narrative-only changes may select the existing plan profile and do not qualify a new binary. No new profile, cache or artifact format is needed.

1. Merge the reviewed work branch into dev after its normal CI. Wait for the exact dev push CI to finish green. Record its run link.
2. Open a same-repository dev → main PR. The existing CI plan checks the event's exact main/dev parents and identical Git trees. It queries the GitHub CI workflow's latest push run for that exact dev SHA, requires successful plan, every configured platform and aggregate ci, the matching qualified-profile step in ci and the existing retained platform evidence artifacts. A successful lookup records the reused run ID in the plan log; verify/qualify jobs are skipped and aggregate ci checks this explicit reuse result. All missing, failed, stale, unavailable, different-tree, different-profile or untrusted PR evidence falls back to the existing full plan.
3. Review the exact base/head and green ci before a normal merge commit. Do not squash promotion or merge a changed head. No automatic merge or permission change. The maintainer reviews changes to CI policy before dev integration; exact source/tree includes the policy and pins, so evidence from a different policy/source cannot qualify the candidate. This is not a substitute for branch protection or protection against a malicious authorized maintainer.

Inputs: GitHub's PR event JSON, checked-out merge commit, root ci.yml plan, read-only GH_TOKEN and GitHub's existing Actions metadata. Output: optional promotion_run (exact successful DEV CI run ID) and normal aggregate ci status. No custom receipt files, new scripts, artifact downloads or external service. Explicit workflow dispatch and release-specific exact-main binary builds remain independent; do not relabel dev binaries as main. The previous Runtime diagnostic archive-audit prototype is not part of this path.

If the exact dev run was narrative-only, absent or expired, complete the full promotion qualification instead. No assertion or platform requirement is removed. Ordinary contributors cannot use a fork PR to obtain reuse. The actual CI procedure is in .github/workflows/ci.yml, and the small check belongs in the existing modules/ci/src/buildctl/ci_support.py.

# Forge Runtime

Shared RustPython runtime for CBPF (CAD-Bridge Python Forge, formerly Forge DEV), Forge CAD Remote and the SolidCraft plugin. The library owns interpreter, frozen Python sources, diagnostics and the generic command boundary; consumer adapters own CAD sessions and permissions.

This repository contains an experimental native and WASM foundation. Native is trusted-only; generic WASM CAD execution and current plugin migration are not production-qualified. No production release exists. The upstream library is now [CBPF](https://github.com/brainboxemb/lib.py.cad.cbpf). This development candidate freezes the first stable CBPF S107 snapshot and uses `from cbpf import ...`. The historical `forge` namespace remains available only through the earlier immutable Runtime revisions; no silent import alias is installed. Runtime S107 qualification is tracked in #158. See [runtime/sources.json](runtime/sources.json).

## Getting started

Install Git, Python 3.12 and Rustup (pinned toolchain in rust-toolchain.toml); Windows needs MSVC Build Tools. For isolated tests no CAD installation is required.

```sh
python -m pip install -r requirements-build.txt
python modules/ci/run.py --dry-run
python modules/ci/run.py --profile fast
python modules/ci/run.py --profile runtime
```

For isolated WASM validation, prepare the trusted guest with `python modules/ci/run.py --profile validation-guest` and use the direct host-library `validate` example. The compatibility worker remains available via `validation-worker-platform`. The independent Git consumer smoke profile exercises ordinary Cargo source dependencies; no separate package manager is required. See the [developer manual](docs/developer_manual.md) for exact Windows/Linux commands, examples and test scope.

## Documentation

This checkout documents its own stable/development snapshot. For the current development plan, handoff and design, read [dev documentation](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/tree/dev/docs) (or the active track named in its handoff). Do not independently maintain a second live plan on main.


- [Public consumer API](docs/api.md)
- [Logging, tracing and probes](docs/observability.md)
- [Python infrastructure modules](modules/README.md)
- [Rust repository standard](docs/rust_standard.md)
- [Design and integration](docs/design.md)
- [Developer manual](docs/developer_manual.md)
- [Development plan](docs/plan.md)
- [Agent handoff](docs/handoff.md)
- [Numbered changes](docs/changes/README.md)
- [Historical log](docs/log.md)
- [Changelog](CHANGELOG.md)
- [Release policy](docs/release_policy.md)

Project-owned source: [MIT](LICENSE). Third-party source and dependencies retain their original terms. See [third-party notices and release audit](LICENSES/README.md). A complete distribution notices audit is tracked in #83.

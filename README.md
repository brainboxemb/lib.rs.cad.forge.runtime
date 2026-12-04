# Forge Runtime

Shared RustPython/Forge runtime for Forge CAD Remote and the SolidCraft plugin. The library owns interpreter, frozen Python sources, diagnostics and the generic command boundary; consumer adapters own CAD sessions and permissions.

This repository contains an experimental native and WASM foundation. Native is trusted-only; generic WASM CAD execution and current plugin migration are not production-qualified. No production release exists. The exact frozen Forge step and source revisions are recorded in [runtime/sources.json](runtime/sources.json).

## Getting started

Install Git, Python 3.12 and Rustup (pinned toolchain in rust-toolchain.toml); Windows needs MSVC Build Tools. For isolated tests no CAD installation is required.

```sh
python -m pip install -r requirements-build.txt
python modules/ci/run.py --dry-run
python modules/ci/run.py --profile fast
python modules/ci/run.py --profile runtime
```

For WASM validation use the development profile `validation-worker-platform`. See the [developer manual](docs/developer_manual.md) for Windows/Linux instructions, examples and test scope.

## Documentation

- [Design and integration](docs/design.md)
- [Developer manual](docs/developer_manual.md)
- [Development plan](docs/plan.md)
- [Agent handoff](docs/handoff.md)
- [Numbered changes](docs/changes/README.md)
- [Historical log](docs/log.md)
- [Changelog](CHANGELOG.md)
- [Release policy](docs/release_policy.md)

Project-owned source: [MIT](LICENSE). Third-party source and dependencies retain their original terms. See [third-party notices and release audit](LICENSES/README.md). A complete distribution notices audit is tracked in #83.

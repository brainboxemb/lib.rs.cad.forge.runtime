# Python infrastructure

| Module | Responsibility |
| --- | --- |
| [ci](ci/README.md) | Profile selection, orchestration, runner setup, reporting |
| [build](build/README.md) | Configuration, verified sources, locks, guest build |
| [verification](verification/README.md) | Independent runtime, guest, host and consumer tests |
| [release](release/README.md) | Source and dependency/license inventories |

Each module owns its own metadata, source and unit tests. Dependencies are declared in its pyproject.toml. The existing `buildctl` namespace and checkout launcher are retained for consumer compatibility. Product Rust and embedded Python tests remain in root tests and crates. Do not put product implementation here or add CAD command behavior to the Runtime.

From repository root: `python -m pip install -r requirements-build.txt` then `python modules/ci/run.py --profile plan`. Individual modules can be tested using their documented unittest discovery command.

Run a single owner with `python -m buildctl.checks --module build` (replace `build` with the module ID). Use `python -m buildctl.checks --style` or `python modules/ci/run.py --profile python-style` for the maintained tooling lint/format gate. The default fast and extended profiles include this check; explicit consumer build actions do not require the developer-only Ruff tool. Formatting and lint follow the same pinned Ruff version, Python target and Google docstring conventions as Forge DEV.

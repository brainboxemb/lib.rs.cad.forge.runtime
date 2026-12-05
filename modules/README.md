# Python infrastructure

| Module | Responsibility |
| --- | --- |
| [ci](ci/README.md) | Profile selection, orchestration, runner setup, reporting |
| [build](build/README.md) | Configuration, verified sources, locks, guest build |
| [verification](verification/README.md) | Independent runtime, guest, host and consumer tests |
| [release](release/README.md) | Source and dependency/license inventories |

Each module owns its own metadata, source and unit tests. Dependencies are declared in its pyproject.toml. The existing `buildctl` namespace and checkout launcher are retained for consumer compatibility. Product Rust and embedded Python tests, repository-wide layout/document checks and the shared source-location regression fixture remain in root tests and crates. The line-sensitive `python/diagnostic_probe.py` and `tests/fixtures/source_locations.py` are directly embedded by Rust tests; they are not development scripts to relocate or reformat. Do not put product implementation here or add CAD command behavior to the Runtime.

From repository root: `python -m pip install -r requirements-build.txt` then `python modules/ci/run.py --profile plan`. Individual modules can be installed with only their documented dependency closure and tested using their own unittest discovery command. The installed controller also supports `python -m buildctl --dry-run`; `modules/ci/run.py` remains the thin checkout bootstrap for shared CI and consumers.

Run a single owner with `python -m buildctl.checks --module build` (replace `build` with the module ID). Use `python -m buildctl.checks --style` or `python modules/ci/run.py --profile python-style` for the maintained tooling lint/format gate. The default fast and extended profiles include this check; explicit consumer build actions do not require the developer-only Ruff tool. Formatting and lint follow the same pinned Ruff version, Python target and Google docstring conventions as Forge DEV.

The historical [test relocation map](test-relocation.json) records the original test paths and the one split lock-policy test. The complete root CI validation remains cheap (roughly one second of actual Python test execution); all owners run in that existing gate rather than adding four independent runner startups to every change. The checkout launcher uses an explicit namespace path extension to keep its own modules ahead of a consuming repository's similarly named tooling. Editable installation is the supported local development mode, as verified independently for each owner.

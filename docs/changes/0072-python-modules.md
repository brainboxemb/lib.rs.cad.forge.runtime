# Change 0072 — Python infrastructure module ownership

Refs #151; maintainer request 2026-12-05. Pause Remote delivery until the Runtime repository is properly arranged. Follow the [shared Python coding style](https://github.com/brainboxemb/meta.cad.solidcraft/blob/main/docs/python-coding-style.md) and existing Forge DEV independently owned module layout.

## Structure

Each infrastructure module owns `ci.yml`, `pyproject.toml`, `src/`, `tests/` and a short README. CI owns profile orchestration, GitHub setup and reporting. Build owns configuration, exact source preparation, Cargo locks and guest construction. Verification owns test runners and qualification evidence. Release owns source and dependency inventories, not distribution authorization. Keep actual Rust and embedded Python runtime product code and tests in their existing locations. Use one shared Python namespace for the existing buildctl command interface, with independently installable src-layout distributions and explicit dependencies. No duplicate implementations. Keep the existing checkout-local entrypoint for dependent Remote checkouts; workflows remain thin and shared.

## Acceptance

1. Inventory source and test ownership; move existing files without changing behavior or removing any tests. Only modify paths, bootstrap, discovery and provenance references required for relocation.
2. Run each module's own tests and the retained root product tests through the existing validate action. Verify module-local packaging, dependency ownership and all previous tests (93 baseline) with no silent omissions.
3. Apply shared public/high-level-first and Google-style Python conventions to maintained scripts; frozen Python and historical fixtures excluded. Audit definition-time exceptions; no changes to public runtime behavior, dependency pins, ABI, security policy or released consumer pins.
4. Qualify fast and extended on Linux/Windows before integrating; retain existing independent consumer/transport checks. Do not mix Remote repair or extra CAD features into this work.

## Status

First relocation commit c335ac19 creates the four owners and relocates 57 files (54 byte-identical). The remaining three path-sensitive moves retain their behavior. Existing root lock test is separated from embedded Python output without changing either assertion. Add ownership tests for exact checkout imports, unique physical owner, test discovery and explicit inter-module dependencies. Qualification pending.

Fast gate 47579492392 passed Linux: 8 product, 25 build, 26 CI, 8 release, 28 verification Python tests (95 total, original 93 plus two ownership tests), 17 core Rust and 2 exact JSON float tests. Reorder primary definitions ahead of helper detail in selected modules; no signature or logic changes. Run extended gate next.

Extended gate 47579639713 passed Linux and Windows on cf0befcd; all existing source and runtime gates retained. Read-only style review 47580155936 used Forge DEV's Ruff 0.11.13 to format and sort imports in all 69 maintained module source/test/launcher files. The AST excluding top-level imports matched for 68; the remaining git_consumer difference is the split of aliased local imports into equivalent separate statements. Add 78 specific source docstrings, remove seven unused import bindings after checking local consumers, rewrite one test-local lambda as an equivalent named function, and enable the standard Google-style lint/format check in fast/extended. Tests follow the Forge DEV docstring exemption. No frozen runtime sources or Rust code changed. Re-run the style gate before final regression qualification.

Style candidate 8e2e5f16 retained all tests, which exposed that validation_worker.GUEST is an existing mock seam although not read by the implementation. Keep the explicit re-export rather than altering the existing test or dropping the seam. Correct local formatting in checks and the test-local helper; review lint and packaging independently before the final qualification.

Independent install review 47580758159 passed: each editable owner installed and tested with no injected PYTHONPATH; pip check green; all four explicit module selections passed. A separate fresh consumer environment with only PyYAML successfully executed all 95 tests through the existing checkout launcher from a foreign cwd and a conflicting buildctl path. Ruff review identified five final formatting/import edits and no AST stepdown violations in maintained module source. Apply exact reviewed formatting, annotate the remaining public tooling functions and add a small definition-order regression test. The annotation audit applies to tooling only; no embedded runtime or product API change.

Typed candidate 1b9e061f passed 96 Python tests (8 product, 25 build, 27 CI, 8 release, 28 verification) and all Ruff lint checks in 47581069964; format check identified one extra blank line in the new stepdown test. Correct that only, record the 28 whole-file relocations plus the one split lock test in modules/test-relocation.json, and run final extended qualification. Previous frozen Forge and Rust trees remain untouched. Independent test identities, release-inventory and transport/replay maintenance paths are checked separately without altering the permanent gate.

## Final extended qualification

Run [47581199714](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47581199714) passed on Linux and Windows at 1055c612. Both platforms ran all 96 Python tests, 19 lightweight Rust tests, 26 runtime tests and 61 independent model references. Linux additionally passed the fixed/dynamic WASM, resource/capability, staged and validation-worker gates; Ruff reported all checks passed and all 69 tooling files already formatted. The Linux style gate took approximately 0.11 s and the sum of Python test-suite execution times was 1.11 s. A Git tree comparison confirms all 58 product/frozen-input/lock/shared workflow blobs are identical to the pre-cleanup baseline. Final local module READMEs document their independently tested dependency closures. Restore fast. Review-only maintenance/transport/replay/test-identity run [47581269053](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47581269053) is a separate required acceptance result; do not merge until it passes.

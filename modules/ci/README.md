# CI orchestration and developer entrypoint

Owns profile selection, runner preparation, orchestration, logging and GitHub reporting. It does not own qualification implementations or frozen sources.

The shared `buildctl` import namespace preserves the existing checkout command interface. From the repository root in a fresh virtual environment, install this owner's dependency closure with `python -m pip install -r requirements-build.txt` and run `python -m unittest discover -s modules/ci/tests`. Repository-wide validation is `python modules/ci/run.py --profile plan`. Tests requiring actual Rust or WASM execution use the configured root CI profiles.


## Promotion

See [the single-qualification procedure](../../docs/developer_manual.md#ci-and-promotion-one-qualification-per-exact-source). The existing CI planner may reuse only an exact successful dev push qualification; the existing aggregate ci check remains required. No extra entrypoint or receipt format.

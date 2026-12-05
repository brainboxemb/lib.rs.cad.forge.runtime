# CI orchestration and developer entrypoint

Owns profile selection, runner preparation, orchestration, logging and GitHub reporting. It does not own qualification implementations or frozen sources.

The shared `buildctl` import namespace preserves the existing checkout command interface. From repository root install the declared local packages with `python -m pip install -r requirements-build.txt` and run `python -m unittest discover -s modules/ci/tests`. Repository-wide validation is `python modules/ci/run.py --profile plan`. Tests requiring actual Rust or WASM execution use the configured root CI profiles.

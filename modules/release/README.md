# Source and dependency release inventory

Owns exact source, lock and dependency license reports. Reports do not authorize a release or redistribution.

The shared `buildctl` import namespace preserves the existing checkout command interface. From the repository root in a fresh virtual environment, install this owner's dependency closure with `python -m pip install -e ./modules/build -e ./modules/release` and run `python -m unittest discover -s modules/release/tests`. Repository-wide validation is `python modules/ci/run.py --profile plan`. Tests requiring actual Rust or WASM execution use the configured root CI profiles.

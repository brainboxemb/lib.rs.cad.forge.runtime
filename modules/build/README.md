# Verified source preparation and guest build

Owns configuration, source inventory/materialization, Cargo lock preparation, guest construction and export contracts. No CAD behavior or release authorization.

The shared `buildctl` import namespace preserves the existing checkout command interface. From repository root install the declared local packages with `python -m pip install -r requirements-build.txt` and run `python -m unittest discover -s modules/build/tests`. Repository-wide validation is `python modules/ci/run.py --profile plan`. Tests requiring actual Rust or WASM execution use the configured root CI profiles.

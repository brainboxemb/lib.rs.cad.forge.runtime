# Independent runtime qualification

Owns independent model references, diagnostic/resource cases, guest and host execution qualification, synthetic peer and ordinary Cargo consumer evidence. No product runtime policy or native CAD authorization.

The shared `buildctl` import namespace preserves the existing checkout command interface. From repository root install the declared local packages with `python -m pip install -r requirements-build.txt` and run `python -m unittest discover -s modules/verification/tests`. Repository-wide validation is `python modules/ci/run.py --profile plan`. Tests requiring actual Rust or WASM execution use the configured root CI profiles.

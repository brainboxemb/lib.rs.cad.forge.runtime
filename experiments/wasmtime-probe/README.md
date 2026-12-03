# Fixed Wasmtime experiment

Use `python modules/ci/run.py --profile wasmtime-probe` after committing the isolated lock. The action first regenerates and qualifies the fixed guest with Node, then uses a separate Wasmtime host and independent Python reference comparison. No source input, CAD or WASI. See issue #28 and change 0010.

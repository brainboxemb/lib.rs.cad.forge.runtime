# Fixed Forge WASM IR parity experiment

Issue #24. Separate lock and build profile, using qualified native pins and verified frozen sources. The guest accepts only an index and host-selected nonzero seed; each instance is single-use. The host compares 32 returned IR objects with independent CPython references. No arbitrary Python, CAD calls or production sandbox qualification. Node is an experiment runner only. Unsupported entropy must fail, not be fabricated.

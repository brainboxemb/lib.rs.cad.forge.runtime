# Change 0058 — Parallel native parity using the standard Rust test harness

Refs [#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90), [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95). Candidate; ID follows pending Change0057. Do not open its qualification PR until Change0057 is integrated and the numbered index is contiguous.

## Measured defect
Warm Linux dev run [47326961482](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47326961482), evidence artifact 15838800405, native controller 96.147 s, Cargo 4.67 s, Rust test execution 91.37 s. The single all_pinned_forge_models_match_independent_cpython test is still running after 60 s and serially executes 49 models. Each invokes the existing fresh native interpreter. Other native contract, diagnostic and host tests remain unchanged.

## Design
Use four independent ordinary #[test] functions and one shared parity helper. Partition the existing ordered, independently generated 49 reference models by index modulo four; assert exact inventory length and expected partition sizes (13/12/12/12). Preserve source filename, every expected IR equality and failure detail, the existing large-stack worker thread, fresh VM construction and no shared interpreter state. Let the standard Rust test harness select concurrency; serial --test-threads=1 remains valid. No separate scheduler, runner or dependency change. If parallel execution fails or exhausts runner resources, retain the original gate pending a bounded correction.

## Acceptance
- Actual preview profile on Linux and Windows reports all four disjoint parity tests and all remaining native tests. Verify the 49-reference invariant and unchanged model inputs.
- Compare native test wall (not Cargo compilation) against warm baseline; report actual results, including cold-cache or runner differences.
- Restore fast for final PR; full existing extended dev/main gates remain mandatory. No production native/WASM API, security, ABI, dependency, source pin or release change.

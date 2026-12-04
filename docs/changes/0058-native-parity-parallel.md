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

## Qualification
[Preview run 47336074729](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47336074729) passed Linux and Windows, all four disjoint parity tests and 26 total native tests on each platform (previously 23). Same inputs, fresh VMs and exact expected IR; source/lock unchanged. Native test execution Linux 37.09 s, Windows 60.12 s. The immediately preceding warm extended dev [47336005655](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47336005655) had native test execution 69.66 / 117.78 s; reductions 46.8% / 49.0% respectively. Different runners and cache lanes mean these are observations, not controlled speedup guarantees. Preview compiled cold (native Cargo 88/189 s); compare the next warm extended qualification after integration. Restore fast. No change to production behavior or required tests.

## Integrated warm gate
Final fast 47337411635 passed; #106 squash merged at 7fe1bb674ce83c03aa8f9264a143f18958b3974e. Actual full warm dev [47337626569](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47337626569) passed all Linux/Windows gates and restored both exact Rust cache keys. Native test execution 34.42 s Linux / 39.87 s Windows vs 69.66 / 117.78 s in prior warm dev. Same 49 model inputs and exact reference comparisons, 26 total native tests both platforms. Full wall 334 s vs 401 s; Linux job 321 s vs 377 s, Windows 204 s vs 274 s. Native Cargo 3.73 / 21.31 s; guest 2.77 / 4.64 s; host 2.43 / 7.05 s. No runtime source, dependency, lock or production gate change. Main promotion #108 preserves the full gate.

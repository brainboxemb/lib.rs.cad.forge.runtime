# Fixed Python resource exhaustion (#33)

Refs #8 and #31. Linux experimental fixed-fixture-only gate. Retain all 40 baseline references, seven Python host capability denials and five engine-level canaries. No arbitrary Python, host imports, CAD, native/consumer pins or locks.

Four extra fixed raw Python scripts run only under Wasmtime: infinite loop with dedicated 1 billion fuel, independent epoch interruption with a 3s wall deadline and nonbinding fuel (same test-only strategy as the WAT epoch canary), repeated 8 MiB allocations under a 96 MiB store cap, and recursion under the normal bounds. Ordinary fixture budgets stay at 10 billion fuel, 256 MiB linear memory, 16 MiB Wasm stack and 15s deadline. These narrower test budgets are not production tuning.

The fixed guest compiles the resource script and executes a real Python prelude before setting a seed-bound result marker. Only then runs the resource body. For traps the host checks the marker via the existing two fixed result getters with a separate bounded inspection allowance, not by resuming Python. Reject unexpected/generic traps or bootstrap failure. Recursion may return exact RecursionError evidence or the exact Wasmtime stack trap. Memory must grow beyond initial size yet stay within the test cap and yield the limiter's growth-failure diagnostic. Discard each negative instance; a new store must reproduce the first baseline result. Node never executes these extra scripts. The Python verifier independently checks exact rows, outcome families, budget values, observed limits and recovery before host side-effect assertions permit final success.

Candidate only; no qualification until actual gate passes.

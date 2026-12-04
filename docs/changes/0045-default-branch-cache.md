# Change 0045 — Trusted default-branch cache warming

Issue [#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90). Status: structural fast gate passed; integration and real default-branch cache warm pending.

## Motivation
Full main promotion #85 took 840 seconds, #88 973 seconds, despite already-qualified dev source trees. Main PR jobs did not restore the heavy Rust dependency cache; dev jobs restored roughly 1 GB per platform. The normal fast PR gate remained under one minute. GitHub cache visibility is scoped to the current branch/PR, its base branch and default branch; dev caches alone do not warm the main lane.

## Design
Add an independent main-only workflow that warms the existing native/validation-worker dependency graphs on Linux and Windows when it is first integrated or when manifests, locks, toolchain or shared action change. Manual dispatch on main is available for cache eviction. Reuse the existing composite build action and validation-worker-extended-platform profile: same Rust toolchain, cache lane, workspace set and source identity as extended. No new dependency resolution or custom artifact transfer. No doc-only trigger, no PR trigger and no change to the required CI workflow or aggregate gate.

The initial warm run costs runner time after main has merged; it is not part of PR latency. It may still miss caches or fail due to runner/network limits. Future main PRs must still run their full configured gate, and a measured cache hit and comparable wall-time improvement are needed before claiming success. Do not warm caches from untrusted PRs or treat cache presence as qualification.

## Acceptance
- Fast tests verify trusted main-only triggers, exact cache identity and a strict subset of the full gate.
- Promote through the existing extended gate. Observe first main warm job and its saved cache, then measure the next comparable main PR.
- Do not claim a warm-cache speedup or remove a required gate before evidence.

## Verification
[PR #93](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/93), [run 47312223543](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47312223543): 70 Python tests and 17 Rust core tests passed; end-to-end wall time 67 s (54 s verify job). The actual warm workflow runs only on main after integration, and a later comparable main PR is required to quantify the cache benefit.

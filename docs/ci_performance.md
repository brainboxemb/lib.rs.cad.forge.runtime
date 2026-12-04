# CI performance

Development target: normal fast PR wall time below 2 minutes, targeted metadata wall time below 3 minutes under normal runner conditions. These are engineering goals, not qualification rules. Report queue delays separately. Compare the same profile and target before/after; do not compare a cold full build with a warm fast gate.

## Measured baseline — 2026-12-04

Wall time is measured from the planning job start to aggregate ci completion using GitHub Actions job timestamps. Individual platform times include provisioning, compilation, tests and post-job cache/artifact work; platform jobs run concurrently. These are observations, not promises.

| Profile / run | Wall | Linux job | Windows job |
| --- | ---: | ---: | ---: |
| [fast #86](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47307333078) | 54 s | 40 s | — |
| [fast #89](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47309495949) | 51 s | 37 s | — |
| [release inventory](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47308228940) | 23 s | 9 s | — |
| [dependency metadata](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47309036639) | 114 s | 47 s | 92 s |
| [extended main promotion #85](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47306190002) | 840 s | 565 s | 830 s |
| [extended dev push, same source tree](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47306154536) | about 6 min | 349 s | 304 s |
| [fast #91](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47311575581) | 44 s | 32 s | — |
| [fast #93](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47312223543) | 67 s | 54 s | — |
| [local examples #93](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47312878339) | 247 s | 163 s | 233 s |
| [extended main promotion #88](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47308694805) | 973 s | 955 s | 880 s |

The main PR missed the reusable Rust cache while the dev push restored about 1 GB per platform. On the main Windows runner the native interpreter compile took 2m36s, the WASM guest 4m04s and the Wasmtime host 3m00s. These are separate compile phases, not the full gate. The default-branch cache scope and PR merge-ref isolation are the primary suspects; source acquisition was only a few seconds. Do not optimize tests away to hide this.

## Current controls

- build.yml defaults to fast. Select heavier profiles explicitly for meaningful acceptance.
- ci.yml defines advisory controller action budgets. The existing per-job summary shows the measured sum and whether it exceeds the budget. This excludes scheduling, toolchain/cache setup and upload time; check GitHub job wall time as well.
- The raw source blob cache uses a profile-independent key bound to the exact source inventory. Every blob is still verified before use. Metadata-only Cargo review uses an independent cache lane; no runtime build is required for the release source inventory.
- Direct local Wasmtime examples use the workspace target/ directory and host profile, just like the controller. Reuse the prepared guest on model-only edits.
- Candidate Change 0047 preserves unchanged generated source trees after actual byte comparison, to avoid unnecessary Cargo freshness invalidation. Do not claim a warm build improvement until measured.
- Read build/report.json, build/runner-setup.json and the job summary first. Inspect Cargo compile, cache restore and post-job timestamps before changing build code.

## Default-branch cache warming

The proposed `Warm default branch cache` workflow runs only on trusted main after lock, manifest, toolchain or shared action changes (also manual on main). It uses the existing native/validation-worker profile with the same cache lane and workspaces as the full extended gate, avoiding an extra staging qualification solely to seed caches. The initial warm build consumes runner time after the merge; no documentation-only push triggers it. Future main PRs still execute all required tests. Verify actual cache save/restore and wall times before declaring an improvement. Cache eviction may require a new manual warm run.

## Next optimization

[#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90): investigate reuse of successful extended dev qualification for an exactly identical main promotion tree, or trusted default-branch cache warming. A reuse design must verify authenticated successful required workflow evidence, exact tree and policy/input identities and fail closed to a full gate. A different commit identity may affect generated guest/worker manifests; any remaining identity-specific checks must still run. Do not deploy this change until the evidence contract is reviewed. Keep shared generic CI workflows aligned with Remote. No main gate is skipped today.

## Runtime layout migration

Change 0049 [local examples](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47320289045) passed both platforms. Linux restored 1060 MiB and built the guest in 3.55 s; the crate move alone has not reduced the archive. Workspace #97 locked metadata passed on both platforms; compare actual build/cache time only after qualification.

Workspace Change 0050 cold local examples [47321074133](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47321074133): 985 s end to end; Linux 556 s, Windows 969 s. Linux guest compile 190 s. Both platforms passed all five actual local example invocations. Compare a warm repeat with identical profile/target before declaring an improvement.

Change 0051/0052 [extended CI 47323199942](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47323199942) passed Linux/Windows, wall 1027 s, including full legacy regression gate; this was a candidate-branch build with the new manifest identity, not a comparable warm-cache baseline.

Change 0053 [fast CI 47323414690](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47323414690) passed in 61 s. Verify a real narrative-only PR after integration; its required aggregate status must remain present.

Change 0054 [Git consumer 47325333944](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47325333944) passed both platforms. Linux guest compile 158 s, independent host consumer 94 s; cold candidate graph. This is a separate release-candidate smoke test, not part of ordinary fast or extended gates.

## Narrative-only updates

Change 0053 is integrated, but the workflow-level concurrency group is still per ref. A docs-only dev push could cancel a running extended dev gate before planning. Hold documentation integration until the active extended run completes; coordinate a standard shared concurrency fix under #90 and Remote #179. This documentation-only PR is the real event proof of the narrow narrative scope, not a runtime qualification.


Real narrative-only [PR #101, run 47327094797](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47327094797): 27 s wall, 11 s primary, 82 Python tests, no Rust or secondary platform. Aggregate ci passed.

## Actual binary sizes versus dependency cache

Inspected the ZIP contents of [extended CI 47323199942](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47323199942) and [Git consumer CI 47325333944](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47325333944); these are actual artifact sizes, not estimates. MiB = 1,048,576 bytes.

| Item | Linux | Windows |
| --- | ---: | ---: |
| Current validation guest (raw WASM) | 28.47 MiB | 28.47 MiB |
| Validation guest (ZIP member) | 7.83 MiB | 7.83 MiB |
| Compatibility worker (raw, guest embedded) | 47.93 MiB | 41.98 MiB |
| Compatibility worker (ZIP member) | 13.17 MiB | 12.40 MiB |
| Compressed Cargo dependency cache saved by extended #98 | 902.28 MiB | 1011.98 MiB |

The archive is not the shipped runtime. Four guest variants in the Linux extended evidence are about 28.5 MiB each; only the current validation guest is needed for the independent source consumer. Git consumer locks contained 115 external package identities on each platform (no native interpreter feature). The separate host .rlib and individual dependency cache contents were not included in evidence, so no claimed size breakdown for those. Use Cargo's standard dependency/fingerprint cache; no Git cache branch or new binary package manager. Inspect actual cache size and warm compilation next.

Extended #98 controller timings (Linux): native runtime 274.67 s, fixed resource qualification 422.15 s, current source input 73.61 s, staged fixed 51.97 s, staged source 56.72 s, worker 49.61 s. The cold native test compilation took 130 s and its test execution 144.11 s. Later guest variants built in roughly 4.8 s each in the same job, host builds in 0.09–3.68 s, showing dependency reuse within the workspace. Cold cross-run cache misses and overlapping historical qualification still dominate the slow gate. Do not equate repeated local recompilation with actual test time.

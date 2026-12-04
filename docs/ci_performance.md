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

Narrative-only [PR #101, run 47327094797](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47327094797) selected plan with rust_enabled=false and no secondary platform. Required aggregate ci passed in 27 s (11 s primary job, 82 Python tests). No Cargo/Rust build or dependency restore. Change0056 has since separated narrative and heavy dev scheduling; actual concurrent event proof follows. See #90 and Remote #179.

Warm final dev [47326961482](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47326961482) passed in 480 s. Linux exact cache restored 942,458,848 bytes, initial native/guest/host compilation 4.67/3.75/3.29 s; Windows exact cache restored 1,040,688,010 bytes but rebuilt six Cranelift/Wasmtime crates, host 118 s. Preceding cancelled Windows run 47326250137 saved that exact new key before host compilation due to cache-on-failure:true. Change0056 uses standard successful-build-only cache options and separates docs-only dev scheduling. No new cache system. Shared workflow and action blobs match Remote dev. PR #104 fast run 47331947402 passed and #104 integrated at 96e72dc2; actual extended dev run 47332821415 is pending.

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

## Warm Linux extended gate: actual controller and execution evidence

From [dev run 47326961482](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47326961482), evidence-Linux-X64 artifact 15838800405, report.json and qualification JSON files. All gates passed. The full wall time was 480 s; these are controller timings, excluding runner/cache setup and artifact upload.

| Action | Controller seconds | Cargo build seconds | Observed additional execution |
| --- | ---: | ---: | --- |
| Native runtime | 96.147 | 4.67 | Native tests 91.37 s |
| Fixed resource | 94.777 | 7.04 | Wasmtime JIT 35.456 s; 58 cases 25.974 s; four resource probes 3.798 s |
| Current source input | 67.851 | 4.48 | 57 IR cases 26.092 s; ten syntax-only cases 0 ms reported; JIT not separately recorded |
| Staged fixed | 48.352 | 9.09 | Wasmtime JIT 35.061 s; nine cases 3.576 s |
| Staged source | 52.512 | 5.75 | JIT and individual case times not separately recorded |
| Validation worker | 46.352 | 7.10 | Actual worker startup and 11 serial cases; no separate JIT measurement |

At least 70.517 s was actual Wasmtime guest compilation, distinct from Cargo. Native parity is dominated by a single test executing all 49 independent reference models serially with fresh interpreters. Fixed and dynamic guest regressions use different ABIs; similar fixture names do not prove redundant coverage. Retain the resource, diagnostic, fresh-instance and recovery checks.

Next bounded optimization: qualify standard Rust test-harness parallelism for disjoint native model partitions without changing the model inventory or interpreter lifetime. Then measure JIT separately for remaining harnesses; consider only standard Wasmtime capabilities if evidence justifies them, and preserve the trusted module and fresh store boundaries. No new cache system or reduced qualification. Change0057 (#105) collects actual Cargo member/dependency output sizes from the independent consumer build.

## Change0056 narrative event proof

[Actual dev push 47333201049](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47333201049) after #101 merge 749682aa: 50 s from plan start to aggregate completion, plan-only, 84 Python tests, no Rust or secondary platform. At completion, both Linux and Windows jobs of earlier extended dev run 47332821415 remained active (not cancelled). Full heavy outcome and cache timings still pending at recording. The new job-level concurrency separation works for this actual event.

## Change0057 actual Cargo footprint

[CI 47332884968](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47332884968), both Linux and Windows passed three actual independent Git consumer cases. Read artifacts 15840775824 and 15840928254 (git-consumer.json).

| Actual Git consumer compiler output | Linux | Windows |
| --- | ---: | ---: |
| forge-runtime .rlib | 429,886 B | 477,014 B |
| forge-runtime .rmeta | 135,959 B | 135,477 B |
| forge-wasmtime-probe .rlib | 997,766 B | 1,310,822 B |
| forge-wasmtime-probe .rmeta | 48,252 B | 47,833 B |
| External library output (logical bytes) | 562,580,885 B (536.52 MiB) | 566,350,955 B (540.11 MiB) |
| Unique external output files | 193 | 198 |
| External package identities with library output | 91 | 91 |
| Final linked consumer executable | 20,296,048 B (19.36 MiB) | 14,071,296 B (13.42 MiB) |

The root/host library outputs are small relative to their dependency graph. This is the actual consumer build graph, not the shared target directory or compressed cache. See [Change0057](changes/0057-cargo-consumer-footprint.md) for per-dependency examples. Native parity candidate Change0058 partitions all 49 fresh model cases across standard libtest tests; actual qualification still required. Wasmtime metadata in the prior warm artifact shows standard parallel-compilation is disabled; enabling it would add Rayon-related dependencies not present in the accepted lock. Measure separately only with an explicit reviewed lock delta; do not silently enable defaults or add a bespoke compiled-code cache.

## Change0056 complete cold and warm extended qualification

Cold [dev 47332821415](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47332821415) and warm [dev 47336005655](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47336005655) both passed all Linux/Windows gates. Same lock, manifests, toolchain, shared workflow/action and profile; intervening changes are documentation and opt-in consumer measurement. Cold run missed both Rust caches, saved 945,012,124 B Linux and 1,045,688,929 B Windows only after successful jobs; warm run restored both exact keys. Actual concurrent docs-only event also passed. No change to the required gate.

| Observation | Cold Linux | Warm Linux | Cold Windows | Warm Windows |
| --- | ---: | ---: | ---: | ---: |
| Platform job wall | 650 s | 377 s | 1105 s | 274 s |
| Core Cargo test compile | 12.48 s | 0.77 s | 32.09 s | 2.86 s |
| Native runtime Cargo | 79 s | 3.63 s | 213 s | 19.45 s |
| Native test execution | 69.25 s | 69.66 s | 112.61 s | 117.78 s |
| First guest Cargo | 126 s | 2.75 s | 339 s | 5.59 s |
| First host Cargo | 87 s | 2.40 s | 240 s | 7.69 s |

Aggregate wall (plan start to required ci completion): 1119 s cold, 401 s warm (6m41s). The earlier partial Windows cache with host rebuild 118 s is no longer reproduced: the warm host compile is 7.69 s. Cold/warm differences include runner variation; no claim that cache flags alone account for all improvement. Warm Linux artifacts 15841868960: controller native 73.37 s, fixed resource 74.723 s, source-input 49.959 s, staged fixed 35.544 s, staged source 38.695 s, worker 33.991 s. Fixed and staged fixed guest compile/host construction 25.860 s each. Warm Windows artifact 15840413755: native 137.375 s, worker 59.25 s. Main default-branch cache warm workflow 47331482252 also passed, but uses the earlier manifest key; verify the next main promotion and trusted main cache save independently.

## Change0058 native parity execution

[PR #106 preview 47336074729](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47336074729) passed both platforms. Four disjoint standard Rust test functions cover the same 49 models; 26 total native tests instead of 23. Test execution 37.09 s Linux / 60.12 s Windows, compared with warm prior 69.66 / 117.78 s (46.8% / 49.0% shorter). Cold native Cargo compiles are not comparable with the warm run; the next integrated warm extended run is needed for full wall benefit. No new scheduler or omitted case. Parallel Wasmtime feature remains a separate experiment (#107 / Change0059); no default feature or lock change on dev.

## Integrated native partition warm gate

[Dev 47337626569](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47337626569) after #106 passed both platforms. Identical accepted cache keys and extended profiles to prior warm dev 47336005655. Timings are observed on separate runners, not a controlled CPU experiment.

| Observation | Before partition | After partition |
| --- | ---: | ---: |
| Linux native test execution | 69.66 s | 34.42 s |
| Windows native test execution | 117.78 s | 39.87 s |
| Linux job wall | 377 s | 321 s |
| Windows job wall | 274 s | 204 s |
| Aggregate required wall | 401 s | 334 s |

All 26 tests passed, including every one of the 49 original fresh model evaluations. Main #108 uses the same exact tree (54eb043d) as qualified dev and runs its full required gate independently. The 3-minute extended target remains advisory; no test has been skipped. Remaining warm Linux cost includes sequential guest JIT and multiple distinct ABI/resource/worker qualifications.

## Main promotion and standard compiler experiments

[Main promotion #108, full run 47337708164](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47337708164) passed both platforms and merged at cec0cd3c. Exact PR merge-ref tree equals accepted dev tree 54eb043d; no gate reuse shortcut. Main PR was cold on both OS (Linux 887 s, Windows 961 s; aggregate 974 s). Old default-branch cache used cache-bin=true; new policy excludes Cargo bin paths, so the cache version may be incompatible even with same key prefix. New trusted main warm workflow is expected on action/manifest changes; check its actual status rather than claiming warm result. No release.

[Wasmtime Change0059 #107](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/107): actual candidate extended 47337589956 passed both OS. Same-run ABBA compiler comparison 47338923197 on four-CPU runners, identical guest bytes and binary per OS, no serialization/cache: Linux serial mean 29.7865 s, parallel 10.952 s (63.23% reduction); Windows 25.0375 s vs 9.2885 s (62.90%). Exact standard Cargo lock adds four identities (346→350) and no prior changes. Actual candidate independent consumer/notice run 47339548435 passed both OS; linked executable increase ~0.31/0.17 MiB, new packages have MIT/Apache-2.0 notice hashes. Peak host RSS not measured. Final fast 47340285371 passed, #107 squash merged at 25ebe14a after #108 promotion; full warm integrated evidence still needed. Details in PR #107; no new cache system or reduced gates.

[Native profile comparison #109](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/109), Linux same-run 47338411990: all 26 native tests passed four invocations. Cold ordinary test Cargo 113 s, tests 47.10 s; cold existing host profile Cargo 251 s, tests 4.54 s. Warm ordinary test Cargo 0.12 s, tests 46.79 s; warm existing host profile Cargo 0.13 s, tests 4.65 s. About 10x faster warm test execution, but extra cold compile 138 s on this runner. Windows comparison pending, no accepted production profile change. Evaluate combined full gate and cache footprint before changing the standard native test profile. Keep core fast unchanged.

## End of focused infrastructure work

Integrated #107 dev [47340562510](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47340562510) passed Linux/Windows (312 s aggregate; fallback cache, not controlled exact warm comparison). Main trusted warm workflow 47340345518 passed both OS. Windows native profile experiment #109 [47340056817](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47340056817) passed all 26 native tests in all four invocations: ordinary cold Cargo 203 s/tests 60.04 s, optimized existing host cold Cargo 419 s/tests 5.80 s; repeat Cargo 0.43/0.39 s, tests 59.54/5.73 s. ~10.39x warm test execution speed, extra 216 s cold compile. No profile change integrated. Maintainer redirected priority to actual runtime/source work; keep performance evidence, do not prolong infrastructure experiments without a concrete functional blocker. Existing gates unchanged.

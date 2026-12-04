# Change 0059 — Evaluate standard Wasmtime parallel compilation

Refs [#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90), [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95). Experimental candidate stacked on Change0058 for a contiguous index; reconcile onto dev after #106 before any integration. No production authorization or implicit lock update.

## Evidence and scope
Warm dev run [47326961482](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47326961482) measured 35.456 s fixed guest JIT and 35.061 s staged fixed guest construction. This is separate from Cargo compilation. The pinned Wasmtime 48.0.10 metadata in artifact 15838800405 declares `parallel-compilation = [dep:rayon, std]`; it is excluded by the current explicit default-features=false feature list. Rayon requires additional dependencies. Prefer the standard upstream option over precompiled executable serialization, unsafe deserialization or a custom JIT cache.

## Design
Resolve the candidate graph using ordinary Cargo metadata in a temporary Git archive of the exact checkout; start with the committed lock, enable only Wasmtime parallel-compilation in the copied root manifest, and let Cargo resolve the newly required edges. Never regenerate the accepted lock, alter the real checkout or publish artifacts as a release. Require every original package identity (including source and checksum) unchanged; allow only new registry packages in the expected Rayon dependency family (rayon, rayon-core, crossbeam-deque, crossbeam-epoch, crossbeam-utils, either). Record new identities, changed existing dependency edges, exact candidate lock SHA and candidate lock bytes for review. The one-shot resolution profile belongs only to the experimental branch and is removed before integration.

A subsequent candidate may use the reviewed exact lock with `--locked` and only that feature, preserve existing compiler, sandbox, watchdog, ABI, memory/fuel/epoch/deadline settings, and run all fixed/dynamic/staged and worker qualification. Measure both compilation cost and actual guest initialization, repeated warm execution, size and external dependencies. Do not equate parallel execution with relaxed resource limits. No change to generic workflow/action or consumer pins.

## Acceptance
- Candidate lock inventory contains no removed/replaced prior package identities or unrelated additions; report dependency licenses for added graph and review explicit delta.
- Independently qualify actual host/guest/worker and Git consumer on Linux/Windows before any integration. Record JIT and warm CI timing against comparable baseline, including runner differences.
- If improvement is not demonstrated, or dependency/security/regression cost is unacceptable, discard experiment. Do not merge a resolution-only profile or release a candidate.

## Exact isolated resolution
[CI 47336881535](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47336881535) passed the ordinary Python validation and isolated Cargo metadata review. Artifact 15842112632 generated a 88,925-byte candidate lock, SHA-256 `8d0be402f3dd93497588d37096825edee1d1c8e1f8a0fdf5640e1d35357254db` (original `8195e7c1cffc14bb431e55f20971dee150f73955098c9a80324fd737c8e7a41d`). All 346 existing package identities/checksums unchanged; 350 candidate packages. Exactly four additions: crossbeam-deque 0.8.8, crossbeam-epoch 0.9.21, rayon 1.12.0, rayon-core 1.13.0 (each declares MIT OR Apache-2.0; metadata is not notice review). The only existing package dependency-edge change is wasmtime 48.0.10 adding rayon. No dependency update, removal or replacement. The temporary review profile is removed. Reconstruct the exact generated lock and verify its Git blob SHA against the downloaded artifact (`b0be9e66d85cbd24255e5bba7b49cdcb42dc5891`). Candidate enables only parallel-compilation, no default features. Record actual extended result and JIT comparison; no merge until reviewed. Added advisory host initialization timing in source and staged-source qualification reports; no API or policy changes.

## Controlled compiler comparison (experimental profile)
Pinned Wasmtime v48.0.10 crates/wasmtime/src/config.rs documents `Config::parallel_compilation(bool)` (default true when the feature is present). Compare it in the same actual candidate binary, same verified zero-import guest bytes and same runner: serial/parallel/parallel/serial Module::new samples, fresh Engine and Module each time, identical safety-related config and no cache or serialization. Check zero imports and exact source ABI; record available CPU parallelism, raw milliseconds and guest size. This is a compilation microbenchmark only; actual full qualification remains separate. Remove the one-shot benchmark profile/harness mode if not retained by explicit review. No runtime API or execution policy changes.

## First actual feature qualification
[Extended candidate 47337589956](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47337589956) passed Linux/Windows, all 26 native tests, existing Linux fixed/source/staged resource/ABI gates and 11 actual worker cases both platforms. Previous dev cache restored as fallback; only new feature dependency compilation required (first host Cargo 26.26/28.06 s). Linux artifact 15842304249 records fixed JIT 14.617 s, staged fixed construction 14.238 s, zero-import source construction 14.197 s, staged source construction 14.616 s. Prior full warm accepted dev fixed JIT 26.267 s, and earlier fixed/staged fixed 25.860 s. Candidate native execution 58.01 s vs accepted 34.42 s on separate Linux runners, illustrating variation; do not infer controlled speedup from full wall. Next run same-binary controlled benchmark with explicit Config parallel true/false. No integration or release.

## Controlled measured result
[Same-run compiler comparison 47338923197](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47338923197) passed both platforms. Artifact 15842681827 (Linux) and 15843845639 (Windows) contain the raw ABBA measurements with four available CPUs, exact same verified guest bytes within each platform, fresh Engine and Module per sample, same binary and config except parallel flag, no serialization/cache.

| Module::new (milliseconds) | Linux | Windows |
| --- | ---: | ---: |
| Serial sample 1 | 29899 | 25001 |
| Parallel sample 1 | 10970 | 9473 |
| Parallel sample 2 | 10934 | 9104 |
| Serial sample 2 | 29674 | 25074 |
| Mean serial | 29786.5 | 25037.5 |
| Mean parallel | 10952 | 9288.5 |
| Reduction | 63.23% | 62.90% |

This is 2.72x / 2.70x module compilation throughput on the measured four-CPU runners, not a 2.7x speedup of the entire runtime or CI. The candidate full regression already passed. Remove temporary benchmark mode/profile. Qualify actual independent Git consumer and locked dependency notice inventory together on Linux/Windows using the existing actions; then remove the one-shot selection profile and restore fast. Candidate remains separate from #108 stable promotion; no silent lock upgrade or publication.

## Independent consumer, dependency notices and footprint
[Candidate consumer/notice run 47339548435](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47339548435) passed Linux/Windows, each three actual public validation cases and all six target/feature metadata graphs. Exact candidate workspace lock SHA unchanged; independent consumer retains 120 external identities (115 prior, four new locked identities and previously locked crossbeam-utils now used). All new packages declare MIT OR Apache-2.0 and each has package-local LICENSE-MIT and LICENSE-APACHE hashes recorded in both actual artifacts (15842946768 and 15844157175). No missing declared licensing metadata. This is not a complete redistribution audit.

| Actual linked consumer / logical outputs | Prior Linux | Candidate Linux | Prior Windows | Candidate Windows |
| --- | ---: | ---: | ---: | ---: |
| Consumer executable bytes | 20296048 | 20623472 | 14071296 | 14254080 |
| External compiler output bytes | 562580885 | 577549098 | 566350955 | 582554206 |
| External output files | 193 | 203 | 198 | 208 |
| Compatibility worker bytes (extended artifacts) | 50254688 | 50580928 | 44021248 | 44204032 |

Worker and consumer executable increases are approximately 0.31 MiB Linux and 0.17 MiB Windows; external compiler output increase 14.28/15.45 MiB. Guest raw size is unchanged within each platform (29,851,113 / 29,854,085 bytes), but actual SHA changes across builds; do not reuse an old guest identity or consumer pin. Peak host RSS under parallel compilation on larger CPU counts was not measured; no change in guest fuel/memory/epoch/ABI policy and actual negative/recovery tests passed. Remove temporary consumer/notice selection profiles and restore normal fast CI. No integration before stable #108 promotion; independently measure full warm dev after any accepted merge. No release authorization.

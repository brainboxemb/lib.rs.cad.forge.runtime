# Change 0065 — Representative generic execution replay

Issue [#120](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/120); follows accepted Change 0064. Measurement only, independent of Remote product migration. No production source, CAD policy, ABI, quota, dependency or lock changes.

## Design

Use the public `Runtime` and ordinary independent Cargo Git/rev consumer from Change 0064. An opt-in profile replays immutable Forge DEV S85 example `model.py` sources against their existing `connector-fixture.json` execute request/response sequences. Materialize both from the pinned Forge commit using existing blob verification/cache; separate fixture inventory, no edits to Forge and no duplicated CAD implementation. The replay peer accepts the next expected command name and JSON arguments only; return the recorded reply. Compare numbers by numeric value for the small recorded finite fixture values. Do not synthesize missing CAD results. Source runner adds a final measurement not present in the upstream connector records; explicitly deny that call after the recorded sequence and classify the measurement as partial construction replay, not successful geometry or publication. Other mismatches are diagnostic failures, not tolerated completions. A standalone sketch may finish without a measurement or fail because no solid exists; report observed behavior rather than manufacture a body.

Run defaults unchanged. Reuse one loaded module with fresh isolated stores; run real probes after replays to verify recovery. Collect actual per-case source size, elapsed, fuel, observed final linear memory, handler time, attempts/dispatched/delivered, request/reply bytes, maximum observed sizes, aggregate decoded bytes plus command names, event trace and first outcome. No peak RSS or pure guest CPU inference. Record source and fixture hashes, runtime/guest identity, default limits, event suppression and missing-call/mismatch details. Preserve all independent smoke cases. A limit hit must be recorded, not silently widened. Keep opt-in profile out of fast and extended default gates. Separate native CAD and larger-model measurements remain Remote/#120 tasks.

## Acceptance

- Exact source/fixture blob verification and strict ordered replay; negative mismatch tests.
- Existing independent consumer cases unchanged, actual replay and recovery on Linux/Windows; retain machine-readable evidence. A reported mismatch/limit is a measurement outcome, not a passed construction. No real geometry claim.
- No production code/lock change and no new capability. Qualification-only PR; update evidence before merge.

## Qualification evidence

[47374826365](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47374826365) passed both Linux and Windows on PR #124 head `776904bd4cb66f0eea98847d850e144d16e3a63c`. Original 3 validation and 9 execution cases, both mismatch negatives and fresh probe recovery passed. Both platforms delivered all 34 recorded construction calls across eight original S85 sources. Each then refused the unrecorded final inspect.measure; none is a complete native CAD result.

| Fixture | Recorded calls | Linux ms | Windows ms | Linux fuel | Windows fuel |
| --- | ---: | ---: | ---: | ---: | ---: |
| absolute_box | 1 | 597.472 | 788.118 | 4017958421 | 4024555470 |
| parameter_box | 6 | 609.755 | 798.254 | 4120167680 | 4123613644 |
| join | 2 | 610.451 | 788.555 | 4045124495 | 4055947301 |
| round_boss | 2 | 606.758 | 793.196 | 4041842748 | 4047956989 |
| round_through_hole | 2 | 614.253 | 801.062 | 4029068539 | 4041686603 |
| path_mixed | 9 | 625.255 | 797.684 | 4122903474 | 4131875570 |
| face_through | 7 | 609.241 | 786.441 | 4091575281 | 4094407306 |
| sketch_plate | 5 | 602.438 | 787.717 | 4043541942 | 4048443068 |

Both platforms: final linear memory 46,399,488 B per case (not peak RSS), largest observed request 174 B and reply 291 B, largest observed aggregate 1107 B. No existing resource ceiling hit by these fixtures; no basis to extrapolate to larger models or real CAD latency. [Linux evidence](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47374826365/artifacts/15861597905), [Windows evidence](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47374826365/artifacts/15862237137). Restore fast selector before integration; keep opt-in measurement profile. #120 remains open for real CAD and larger-model measurements. #125 tracks the multi-file source design; plugin #9 tracks consumer-specific WIT migration design.

# Change 0065 — Representative generic execution replay

Issue [#120](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/120); follows accepted Change 0064. Measurement only, independent of Remote product migration. No production source, CAD policy, ABI, quota, dependency or lock changes.

## Design

Use the public `Runtime` and ordinary independent Cargo Git/rev consumer from Change 0064. An opt-in profile replays immutable Forge DEV S85 example `model.py` sources against their existing `connector-fixture.json` execute request/response sequences. Materialize both from the pinned Forge commit using existing blob verification/cache; separate fixture inventory, no edits to Forge and no duplicated CAD implementation. The replay peer accepts the next expected command name and JSON arguments only; return the recorded reply. Compare numbers by numeric value for the small recorded finite fixture values. Do not synthesize missing CAD results. Source runner adds a final measurement not present in the upstream connector records; explicitly deny that call after the recorded sequence and classify the measurement as partial construction replay, not successful geometry or publication. Other mismatches are diagnostic failures, not tolerated completions. A standalone sketch may finish without a measurement or fail because no solid exists; report observed behavior rather than manufacture a body.

Run defaults unchanged. Reuse one loaded module with fresh isolated stores; run real probes after replays to verify recovery. Collect actual per-case source size, elapsed, fuel, observed final linear memory, handler time, attempts/dispatched/delivered, request/reply bytes, maximum observed sizes, aggregate decoded bytes plus command names, event trace and first outcome. No peak RSS or pure guest CPU inference. Record source and fixture hashes, runtime/guest identity, default limits, event suppression and missing-call/mismatch details. Preserve all independent smoke cases. A limit hit must be recorded, not silently widened. Keep opt-in profile out of fast and extended default gates. Separate native CAD and larger-model measurements remain Remote/#120 tasks.

## Acceptance

- Exact source/fixture blob verification and strict ordered replay; negative mismatch tests.
- Existing independent consumer cases unchanged, actual replay and recovery on Linux/Windows; retain machine-readable evidence. A reported mismatch/limit is a measurement outcome, not a passed construction. No real geometry claim.
- No production code/lock change and no new capability. Qualification-only PR; update evidence before merge.

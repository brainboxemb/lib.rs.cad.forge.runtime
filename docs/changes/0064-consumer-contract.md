# Change 0064 — Consumer contract and generic execution transport

Refs #73, Remote #123/#157. Maintainer approved direction 2026-12-04 after rejecting feature-by-feature runtime work. #117 closed without merge; its evidence remains in history. Read [consumer API](../api.md) and [observability](../observability.md) first.

P0: implement and qualify one backend-neutral facade over existing WASM execution lifecycle; strict envelope/limits, consumer-owned command authorization, typed report and live ordered callback events. No CAD-specific types, effects, ownership, schema mirror or geometry. Public probes and independent Cargo consumer with exact guest identity. Keep existing source/lock pins, current qualified legacy consumer routes and security limits; no implicit permission increase. Document actual API and unsupported features. On independent Linux/Windows acceptance, promote and hand off to Remote before any optional improvements.

P1: remove superseded CAD-specific library interfaces after consumer migration; retain relevant tests/history. Reuse existing Forge examples for qualification, not implementation. No production authorization, dependency upgrade or release.

## Implementation decisions and early evidence

The regular Cargo feature `execution` excludes `staged-abi` and all old CAD policies; `staged-abi` depends on `execution` solely for compatibility. Extracted the existing Wasmtime lifecycle into host_core rather than duplicating the VM or ABI. The public facade takes owned Send+'static handler/sink and returns a report (no outer Result after run starts); shared consumer handles can retain session/log state. SHA-256 uses the existing locked sha2 0.10.9 package as a direct dependency; Cargo.lock changes only one local member dependency line, no external identity/version/checksum changes. Guest source and six-i32 ABI unchanged; current Python runner still selects SolidCraft, not claimed Mitcad support. Buffered combined Python output is not streamed; host command events are live. No new CAD-specific logic.

Initial shared lifecycle/legacy combined 47362121631 passed Linux before independent consumer gate. First combined independent gate 47363015794 failed both OS in the architecture guard because it incorrectly inspected a retained transport test literal, not production code. Corrected guard to inspect production code before cfg(test), preserving all legacy tests; rerun 47363450543. Qualification status must be checked live before integration. Remote #123 has the exact API contract and candidate status; no pin change requested.

Linux actual independent Git consumer and retained legacy gate in run [47363450543](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47363450543) passed (artifact 15855163026). 90 controller tests, 32 host library tests, 15 prior named scenarios, retained WAT/fixed/parameter/hole cases; three old validation cases and nine actual execution scenarios with the new execution-only crate feature. Actual probe denial and echo/recovery passed. The generic-roundtrip run emitted 15 ordered events, 3 attempts/dispatched/delivered, 175 request bytes, 239 response bytes, 4,027,630,117 fuel, 46,399,488 final linear-memory bytes (not peak RSS), 794.611 ms elapsed. Commands: arbitrary future.command, normal Forge solid.box, inspect.measure (synthetic consumer). Malformed JSON produced 2 attempts / 0 dispatched; the late-handler test returned Timeout after 15.007 s with 1 dispatched / 0 delivered (demonstrates reporting after blocking handler returns, not forcibly cancelling native I/O). All metadata-only events had zero dropped in these cases. No real CAD geometry claim. Windows independent gate also passed (artifact 15854933351; aggregate green). All three prior validation and nine new execution cases and probe passed. Actual Windows successful run: 15 ordered events, 3 dispatched/delivered, 175/239 request/reply bytes, 761.472 ms elapsed, 46,399,488 final memory bytes, 4,034,683,286 fuel. No dropped events. Full extended retained regression gate follows on identical executable code.

## Integrated qualification checkpoint

Final extended regression [47364881876](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47364881876) completed successfully on Linux and Windows on exact PR #118 HEAD `80164324969ac11072cbe8c6b56114f0804b79f2`. PR #118 squash-integrated on dev at `daa1d05af7c9b25aeed9d3b3fae992aa7d6707d9`; both commits have tree `80da5d53affd429209f6ca80c981b845e5ee2ee3`. Integrated dev [47367398475](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47367398475) and main promotion [47367442457](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47367442457) passed Linux/Windows. Main #119 merged at `158663d2463f5bc8f5b597e17be2974516d465dc`, identical tree `80da5d53affd429209f6ca80c981b845e5ee2ee3`. The final-revision independent guest/consumer identity gate [47369474681](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47369474681) passed both OS; do not relabel a PR artifact. Remote #123 has the integrated revision and consumer responsibilities. No consumer pin or permission changed. Representative model resource measurement is tracked separately in #120; synthetic three-command success is not real CAD or large-model acceptance.

## Exact main consumer acceptance

Temporary branch-only trigger `745514f292ecbae8f0b48542d1b6e8da740169e0` (not a dependency pin) checked out the exact stable main commit `158663d2463f5bc8f5b597e17be2974516d465dc`, invoked existing `git-consumer` profile and independently asserted manifest and consumer identities. Both platforms passed all nine execution scenarios, three validation scenarios and actual probes. Evidence: [Linux artifact](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47369474681/artifacts/15857578612), [Windows artifact](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47369474681/artifacts/15856999502).

| Actual generic roundtrip | Linux | Windows |
| --- | ---: | ---: |
| Elapsed | 721.272 ms | 484.920 ms |
| Fuel | 4027513410 | 4037002343 |
| Final linear memory | 46399488 B | 46399488 B |
| Handler time | 17 us | 20 us |
| Commands dispatched/delivered | 3/3 | 3/3 |
| Request/reply bytes | 175/239 | 175/239 |
| Event count/dropped | 15/0 | 15/0 |

Execution guest SHA-256 Linux: `2ca14400b6b883476d49fac53046561a18add7f19b1948c9fbf7019f3327a1e5`; Windows: `164a925e6da25721304dcd84126c8e2f8f4722daa33cdeb2239166a63af8a7c0`. Build-platform hashes differ: exact provenance and pair are required; cross-platform byte reproducibility not established. Remote #123/#217 received this result. The stable revision is accepted for experimental consumer migration only; real native CAD acceptance, Remote's resolved lock, product permission and publication remain consumer gates. No release.

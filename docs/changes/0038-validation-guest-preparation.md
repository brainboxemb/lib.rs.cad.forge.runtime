# Change 0038 — Prepare validation guest independently of native host (#81)

Introduced in [commit c83d761a](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/c83d761a). Original file: `validation-guest-preparation.md`.

Refs #73 and Remote #157. Factor existing zero-import guest compilation and immutable identity into `prepare_guest` and a `validation-guest` profile. The existing worker uses the same function; no guest ABI, source inventory, policy, dependency or lock change. Guest manifest records only input identity and lock hashes, never a successful qualification. Direct Rust library consumers compile their own native host and must test the actual embedded guest and app identity. No separate worker needs to be built to obtain the guest.

Test action graph and manifest identity with a mocked build (not runtime evidence). Qualify existing validation-worker Linux/Windows with all prior library/transport/serial cases; its handshake independently checks the exact prepared guest identity. Do not change the current Remote pin or distribution in this slice. Restore fast selection after acceptance.

## Evidence

Exact head `37c511846194d9108d881cf6b485e5d60a0f0694`, [47302846293](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47302846293): Linux job 144938503067 / artifact 15825373805 and Windows job 144938503112 / artifact 15825288170. Both passed 58 controller tests, two library units, one transport unit and all 11 serial source cases, including recovery and no syntax effects. Worker handshake compared the prepared guest identity. No source/ABI or lock changes in this slice. Restore fast selection; direct linked Remote remains a separate consumer qualification.

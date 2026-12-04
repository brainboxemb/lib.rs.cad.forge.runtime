# Prepare validation guest independently of native host (#81)

Refs #73 and Remote #157. Factor existing zero-import guest compilation and immutable identity into `prepare_guest` and a `validation-guest` profile. The existing worker uses the same function; no guest ABI, source inventory, policy, dependency or lock change. Guest manifest records only input identity and lock hashes, never a successful qualification. Direct Rust library consumers compile their own native host and must test the actual embedded guest and app identity. No separate worker needs to be built to obtain the guest.

Test action graph and manifest identity with a mocked build (not runtime evidence). Qualify existing validation-worker Linux/Windows with all prior library/transport/serial cases; its handshake independently checks the exact prepared guest identity. Do not change the current Remote pin or distribution in this slice. Restore fast selection after acceptance.

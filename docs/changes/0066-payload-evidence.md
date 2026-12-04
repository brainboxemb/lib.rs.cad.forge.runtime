# Change 0066 — Catalog payload evidence and v1 boundary qualification

Issue [#127](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/127). Measurement and negative regression only; do not change production transport, resource caps, ABI, dependencies, Forge snapshot or consumer pins. A later ABI proposal requires explicit acceptance.

## Design

Use existing catalog build artifacts at immutable commit 84b4527b5f2eb3953b5665350e4fccf6108ad809, exact Git blob verification and existing source cache. Audit three Coupler variants, recording per-model built_source_sha separately from the build-plan Forge pin. Compare actual observed native command params with compact and default Python JSON encoding; compare raw MCP reply text and compact decoded JSON separately. These artifacts are not replayable whole models. For v1 reproduction send selected unchanged recorded argument objects through a synthetic generic callback with no native CAD connection. Verify exact 4096/4097-byte request and 65536/65537-byte serialized reply boundaries, real guest denial before handler dispatch for large catalog params, preserved first failure and fresh probe recovery. Never fabricate geometry or execute a recorded CAD command. Test-only opt-in profile, keep fast/extended defaults unchanged. Evidence records exact runtime/guest/catalog identities and case metrics; distinguish requested wire bytes from charged bytes for rejection before decode.

## Acceptance

- Exact immutable build plan, command and session blobs; check per-model attribution and known oversized request examples. No inferred per-artifact Forge provenance from plan alone.
- Actual public Cargo consumer and guest on Linux/Windows; exact limit edges, all seven known oversized records, no handler invocation for rejected input, metadata-only event trace, fresh recovery. Existing consumer smoke remains intact.
- No production code, ABI, limit, dependency or lock changes. Document evidence and restore fast before integration.

## Qualification evidence

[47378605682](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47378605682) passed Linux and Windows on exact PR #128 head `81367877d0a4b7ba1952674e93a0a66408d3ff29`. Earlier 47378214687 failed on a test-only Rust integer inference compile error; explicit usize corrected it without changing production code. Existing independent consumer tests and recovery retained. [Linux evidence](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47378605682/artifacts/15862931533), [Windows evidence](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47378605682/artifacts/15863657605). Both platforms produced identical boundary outcomes:

| Case | Request bytes | Planned reply bytes | Status | Dispatched / delivered |
| --- | ---: | ---: | --- | --- |
| Request edge | 4096 | 2 | guest_failed (intentional marker) | 1 / 1 |
| Request over | 4097 | 2 | limit_exceeded | 0 / 0 |
| Reply edge | 2 | 65536 | guest_failed (intentional marker) | 1 / 1 |
| Reply over | 2 | 65537 | limit_exceeded | 1 / 0 |
| Center command 24 | 4185 | 2 | limit_exceeded | 0 / 0 |
| Center command 30 | 4188 | 2 | limit_exceeded | 0 / 0 |
| Center plain command 24 | 4185 | 2 | limit_exceeded | 0 / 0 |
| Center plain command 30 | 4188 | 2 | limit_exceeded | 0 / 0 |
| Edge plain command 74 | 6501 | 2 | limit_exceeded | 0 / 0 |
| Edge plain command 77 | 6474 | 2 | limit_exceeded | 0 / 0 |
| Edge plain command 80 | 6468 | 2 | limit_exceeded | 0 / 0 |

Every rejected request has zero charged request bytes (pre-decode refusal); do not infer original attempted size from these counters. The edge success cases deliberately raise a final diagnostic marker after a successful generic callback; they do not create a CAD model. No real geometry claimed. The audit uses default Python JSON encoding for recorded args, not compact JS serialization. Center/plain maximum compact/default request 4178/4188 B, Edge 6491/6501 B; Python compact decoded reply maxima 52093 B Center/plain, 51732 B Edge (not the exact serde_json wire). Raw MCP text max 92256 B. See catalog-payload-audit.json and payload-boundary.json in artifacts. Keep #127 open for explicit approved cap design and actual consumer acceptance. Restore fast selector before integration.

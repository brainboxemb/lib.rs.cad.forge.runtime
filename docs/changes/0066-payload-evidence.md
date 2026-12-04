# Change 0066 — Catalog payload evidence and v1 boundary qualification

Issue [#127](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/127). Measurement and negative regression only; do not change production transport, resource caps, ABI, dependencies, Forge snapshot or consumer pins. A later ABI proposal requires explicit acceptance.

## Design

Use existing catalog build artifacts at immutable commit 84b4527b5f2eb3953b5665350e4fccf6108ad809, exact Git blob verification and existing source cache. Audit three Coupler variants, recording per-model built_source_sha separately from the build-plan Forge pin. Compare actual observed native command params with compact and default Python JSON encoding; compare raw MCP reply text and compact decoded JSON separately. These artifacts are not replayable whole models. For v1 reproduction send selected unchanged recorded argument objects through a synthetic generic callback with no native CAD connection. Verify exact 4096/4097-byte request and 65536/65537-byte serialized reply boundaries, real guest denial before handler dispatch for large catalog params, preserved first failure and fresh probe recovery. Never fabricate geometry or execute a recorded CAD command. Test-only opt-in profile, keep fast/extended defaults unchanged. Evidence records exact runtime/guest/catalog identities and case metrics; distinguish requested wire bytes from charged bytes for rejection before decode.

## Acceptance

- Exact immutable build plan, command and session blobs; check per-model attribution and known oversized request examples. No inferred per-artifact Forge provenance from plan alone.
- Actual public Cargo consumer and guest on Linux/Windows; exact limit edges, all seven known oversized records, no handler invocation for rejected input, metadata-only event trace, fresh recovery. Existing consumer smoke remains intact.
- No production code, ABI, limit, dependency or lock changes. Document evidence and restore fast before integration.

# Change 0047 — Preserve verified generated source timestamps

Issue [#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90). Status: actual Linux/Windows example qualification passed; final fast gate pending.

## Motivation
Every source preparation currently deletes and copies the generated frozen directory even when all inputs have identical bytes. Repeated local preparation can invalidate Cargo's freshness checks; guest profiles also recopy the same tree. Avoid this I/O without trusting a timestamp or weakening source verification.

## Design
Compare actual regular-file bytes and relative directory names against the already verified staging tree. If identical, keep the destination unchanged; otherwise replace the entire generated directory with fresh file mtimes, removing stale files. Do not copy an old source mtime onto changed bytes because Cargo could consider it fresh. Reject links/junctions/special files and overlapping directories. Reuse the helper for native frozen sources and all guest preparations. Existing source blob verification, portable patches, independent references, Cargo locks and qualification gates remain unchanged.

## Acceptance
- Unit tests prove unchanged mtimes, changed same-size bytes, stale-file cleanup, invalid links/overlap and repeated verified source preparation.
- Run actual local-examples qualification on Linux/Windows and extended gate before promotion.
- Measure subsequent warm build behavior; no unmeasured speedup claim.

## Verification
[PR #94](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/94), [fast run 47313524509](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47313524509) passed. The next targeted Linux/Windows local-examples gate exercises actual source preparation and guest building; the full gate remains required before main promotion.

[Actual example run 47313853529](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47313853529) passed on both platforms. Restore fast. No same-machine timing benefit claimed.

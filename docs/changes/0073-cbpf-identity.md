# Change 0073 — Canonical CBPF source repository

Refs #156. Maintainer request 2026-12-06: Forge DEV was renamed to CBPF (CAD-Bridge Python Forge), including the GitHub repository.

## Scope and evidence

Use `brainboxemb/lib.py.cad.cbpf` for current source and replay acquisition, inventory review, and current documentation. Preserve all historical records and the existing public schema keys, package namespace, source revision and Cargo locks. A repository locator is not a new source version. Verified the renamed repository's S103 tree `616791e376bd239b52a2415c98013e8617295d70` at commit `4b14c5f7ca50a64c79bac759205d8f6207c45551`: 205 Python source files, 113 fixture records and 16 replay file records, all 334 exact blob IDs and byte counts match, zero mismatches. No source patches, Rust/ABI changes, authorization changes or release. Preserve the UNKNOWN redistribution restriction, and old consumer pins.

## CBPF package transition (separate qualification)

The first stable CBPF snapshot S107 is `dc18a8448bc26abc7b377490ef59a676cc71464c` (tag `snapshot/step0107`), distribution and import `cbpf`, 210 files under `src/cbpf`. All 113 existing fixture paths still exist; 57 fixture source blobs differ, including renamed imports. Existing source replay and independent expected IR must be reviewed rather than silently regenerated. Native and WASM embeddings, validation, source examples, actual host/guest pairing and consumers must migrate together with explicit package policy. Do not mix the new source snapshot into a locator-only qualification or silently alias arbitrary model imports. S103 remains the accepted compatibility source until this separate gate passes.

## Acceptance

- Exact old inventory review using the new canonical repository, with identical source/fixture records.
- Retained extended Linux/Windows qualification and recorded replay, preserve lock and product source hashes.
- Restore fast, integrate dev, promote qualified stable tree to main by merge commit. Notify Remote, preserving the existing immutable pin and original generated provenance until coordinated migration.
- S107 implementation/qualification remains separate work; do not claim new source support from this change.

Retained extended qualification [47645772143](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47645772143) passed Linux and Windows at d857a888: all 61 independent CPython references, 26 native runtime tests per platform, Linux WASM/resource/staging gates and both-platform validation worker passed. Source checkout and replay gates follow; no source or lock changes in the following temporary profile selections.

Canonical inventory checkout [47646475876](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47646475876) passed. Decoded the generated candidate inventory from the actual Git checkout; it equals the live forge group after sorting source and fixture records, including repository, commit, version, all 205 source and 113 fixture rows. Run the existing recorded execution replay profile next.

Recorded replay [47646614956](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47646614956) passed on Linux and Windows with unchanged S103 source and recorded connector evidence. Restore the default fast profile for integration.

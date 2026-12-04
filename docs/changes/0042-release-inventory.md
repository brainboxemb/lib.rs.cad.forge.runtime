# Change 0042 — Immutable release source inventory

Issue #83. Status: implemented on candidate branch, qualification pending.

## Motivation
A release must identify the exact runtime, Forge snapshot, toolchain and dependency locks independently of a moving development branch.

## Design
Read an exact Git commit's source inventory, package manifests, four Cargo locks, patch list, license notices and source-check ABI definition. Produce deterministic JSON containing identities and SHA-256 values; never run a dependency update or release operation. The locked package inventory is a starting point for license review, not a linked-binary SBOM. Retain the pinned RustPython Python standard library PSF license. Keep Forge DEV #359 and the remaining per-file and dependency review as release blockers.

## Acceptance
- Focused release-inventory profile runs tests and generates the actual checkout's inventory with no Rust build or CAD.
- Verify immutable revision requirement, lock/package and RustPython/stdlib revision consistency, deterministic output, and relative documentation links. Document limitations; no publication, consumer pin or permission change.
- Restore fast after qualification. Future artifact manifests must separately bind actual guest and executable checksums and test evidence.

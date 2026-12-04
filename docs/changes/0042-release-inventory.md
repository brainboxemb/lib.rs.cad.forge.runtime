# Change 0042 — Immutable release source inventory

Issue #83. Status: implemented and independently qualified; integration pending.

## Motivation
A release must identify the exact runtime, Forge snapshot, toolchain and dependency locks independently of a moving development branch.

## Design
Read an exact Git commit's source inventory, package manifests, four Cargo locks, patch list, license notices and source-check ABI definition. Produce deterministic JSON containing identities and SHA-256 values; never run a dependency update or release operation. The locked package inventory is a starting point for license review, not a linked-binary SBOM. Retain the pinned RustPython Python standard library PSF license. Keep Forge DEV #359 and the remaining per-file and dependency review as release blockers.

## Acceptance
- Focused release-inventory profile runs tests and generates the actual checkout's inventory with no Rust build or CAD.
- Verify immutable revision requirement, lock/package and RustPython/stdlib revision consistency, deterministic output, and relative documentation links. Document limitations; no publication, consumer pin or permission change.
- Restore fast after qualification. Future artifact manifests must separately bind actual guest and executable checksums and test evidence.

## Verification
[PR #87](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/87), exact head `f0fa247d88e46a5319dfa06b821e1d8b07f059f5`: [CI 47308228940](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47308228940) passed. 64 Python tests, including identity, deterministic output and documentation links, and actual inventory generation for the tested Git merge commit `e4fbd8ea4bd64263c1bad276e8880f0cba600e92` (all four locks). No Rust compilation or release action. Restore fast selection; source inventory generation remains available explicitly. This evidence is not qualification of a distributable binary.

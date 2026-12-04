# Change 0043 — Dependency licensing review inventory

Issue #83. Status: implemented on candidate branch, qualification pending.

## Motivation
Review licenses against exact resolved package identities instead of a generic list of technologies.

## Design
Run locked Cargo metadata for the core, native interpreter, WASM guest variants and Wasmtime host variants on Linux/Windows. Record package identity, features, declared license expression/file, repository and hashes of bounded package-local notice files. Match every reported package against its immutable lock inventory; keep manifest and lock bytes unchanged. No compilation or redistribution. Metadata may include build and dev dependencies, so this is not a binary SBOM or a license grant.

## Acceptance
- Linux/Windows targeted profile generates seven graph inventories using committed locks.
- Unit tests cover exact identity, package-local notice handling, graph reachability and rejection of unlocked dependencies.
- Keep missing declarations explicit; do not infer compatibility or redistribution rights from SPDX metadata. Upstream Forge DEV #359 and actual per-file review remain open.
- Restore fast after qualification; no execution changes or consumer repins.

# Change 0043 — Dependency licensing review inventory

Issue #83. Status: integrated in dev.

## Motivation
Review licenses against exact resolved package identities instead of a generic list of technologies.

## Design
Run locked Cargo metadata for the core, native interpreter, WASM guest variants and Wasmtime host variants on Linux/Windows. Record package identity, features, declared license expression/file, repository and hashes of bounded package-local notice files. Match every reported package against its immutable lock inventory; keep manifest and lock bytes unchanged. No compilation or redistribution. Metadata may include build and dev dependencies, so this is not a binary SBOM or a license grant.

## Acceptance
- Linux/Windows targeted profile generates seven graph inventories using committed locks.
- Unit tests cover exact identity, package-local notice handling, graph reachability and rejection of unlocked dependencies.
- Keep missing declarations explicit; do not infer compatibility or redistribution rights from SPDX metadata. Upstream Forge DEV #359 and actual per-file review remain open.
- Restore fast after qualification; no execution changes or consumer repins.

## Verification
[PR #89](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/89), head `687e3d5e2f86a03aa62e3d869d9f07a9f46db490`: [CI 47309036639](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47309036639) passed (Linux job 144959500905, Windows job 144959501211). 66 Python tests and all seven metadata graphs per platform. All reported packages declared a license or license file; this is not review of the declared terms. Native interpreter graph: 249 Linux / 247 Windows packages; WASM validation and staging 227 each; Wasmtime host 111 Linux / 110 Windows. No lock changes. Final follow-up restores fast and improves historical traceability only.

Maintainer clarification 2026-12-04: explicitly record the pinned Forge DEV license as UNKNOWN, in human documentation and machine-readable source inventory. Bind this declaration to the exact pinned revision and do not infer redistribution rights. This is not a development or branch-promotion blocker. Keep the metadata-only profile in an independent cache lane so it cannot evict or unnecessarily load the Wasmtime compiled-target cache. Targeted license graph gate above is unchanged; final source-status and cache selection need fast verification.

Final fast CI [47310596020](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47310596020) passed; #89 squash merged as 2e8420f08f4eed2d39eb454907d2f5921e66ceda. No release authorization.

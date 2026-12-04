# Change 0052 — Centralize workspace release and dependency metadata

Issue [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95). Integrated in dev 8f103d00.

## Scope
Use standard Cargo workspace.package for one runtime release version, license, Rust edition and minimum supported toolchain. All members inherit these values. Centralize the direct dependency declarations and exact pins in workspace.dependencies; members inherit dependencies and declare only their own optional/features selection. Preserve the existing package names, 0.1.0 version, all source/checksum/lock identities, codegen profiles and acceptance gates. No version bump, publication or consumer pin change.

Update offline source inventory to resolve standard workspace package inheritance and check each member against the one lock. Keep version changes explicit in a release PR; Cargo metadata --locked and the source inventory must agree on member versions.

## Acceptance
- Three members inherit common metadata and shared dependency pins; Cargo metadata --locked passes on both platforms without lock modification.
- Source inventory correctly resolves inherited package metadata and rejects mismatched locked versions. Actual local examples and extended gates still pass.
- Document one version source and immutable tag/rev consumer contract, no custom distribution branch or unauthorized bundled release.

## Verification
[Metadata CI 47322205490](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47322205490) passed Linux and Windows without a lock change. The lock blob 180942771b76db01cb2fae163d884d7a84f5cbe3 is identical to the #97 candidate. Actual source inventory and runtime builds remain to be qualified.

[Extended CI 47323199942](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47323199942) passed without dependency updates. Actual source inventory remains a separate release-candidate check. No version bump or tag.

Final fast [47326056883](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47326056883) passed; #98 squash merged at 8f103d006373652e7228a619a8ed6e86c890833f.

# Change 0060 — Consume immutable Forge DEV root-layout snapshots

Refs #111, #54, #73. Maintainer requested 2026-12-04.

Forge DEV now maintains one root src/forge package, examples and tests. Accepted steps are tagged snapshot/stepXXXX on archive/steps; step.txt identifies the active milestone. Do not fetch a moving branch or construct paths from the step label. Keep the existing explicit source inventory and exact Git blob verification.

First migrate only the current Step0077 source identity from legacy b54cb6c0c267fe2c4a6695e985156bc78d1f9f34 to archived snapshot/step0077 commit 4ceb1a4873b30f6696bf39e38380970ac966a95c. The upstream recursive tree was not truncated; all 167 package files and 91 fixture rows match their exact prior blob and length at root-relative paths, with no additional Python package files. Retain all targets, expected IR and source bytes, 49 reference cases, package version, Rust pins and runtime behavior. Record the legacy commit as historical provenance here; update current source identity and UNKNOWN license record together without granting redistribution. No upstream or consumer changes.

Acceptance: root paths resolve at the immutable commit, exact source and fixture checks pass, full native/guest/host qualification and independent Git consumer pass on Linux/Windows. Restore fast. Review latest accepted snapshot separately for behavioral upgrade and new fixtures; never silently equate path migration with new modeling support. No release.

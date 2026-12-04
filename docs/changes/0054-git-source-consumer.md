# Change 0054 — Qualify ordinary Cargo Git source consumption

Issue [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95), Remote [#179](https://github.com/brainboxemb/tool.cad.forge.remote/issues/179). Integrated in dev 85d79123.

## Design
Qualify the standard Rust source distribution mechanism without publishing a tag. Create a temporary independent consumer with ordinary Cargo git/rev dependencies on the exact checked-out runtime Git revision (local file URL, not a path dependency). Use the root workspace lock as a seed for the temporary consumer's own lock; allow Cargo to resolve its different package IDs once, reject any external package identity/checksum outside the accepted workspace lock, then build and run with --locked. Never modify the runtime lock or consumer repository. No .deps clone, frozen source preparation inside a Cargo dependency checkout or custom package registry.

Use only the transport-neutral root crate (no interpreter feature) and reusable default host library. Prepare the version-bound zero-import WASM guest using the existing trusted local source build; verify its revision and SHA and pass it as an ordinary file to the consumer. Exercise actual syntax valid/invalid and IR validation through the public host API, with no worker executable, CAD system or native fallback. The temporary native interpreter is not qualified for direct git dependency use: its frozen tree is a checkout-local build input. This is a local Git dependency test, not a network release, published artifact, actual CAD acceptance or remote tag availability proof.

## Acceptance
- Unit tests reject changed external package identities/checksums and unpinned local git packages; root lock unchanged.
- Actual independent Cargo consumer builds and runs on Linux and Windows with its own locked graph and prepared guest.
- Document ordinary Git tag/rev syntax and separate guest build, current transitional package name and limitation. No public bundled distribution while Forge licensing is UNKNOWN. No consumer pin or release authorization.

The evidence records the independent consumer lock SHA-256 as well as the workspace lock and guest SHA-256. Cargo may prune unused workspace dependencies; every retained external identity must already be present in the accepted workspace lock. This does not claim that downstream feature selections are universally identical.

## Verification
[PR #100](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/100), [CI 47325333944](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47325333944) passed both platforms. Actual Cargo git/rev dependencies on the checked-out merge commit, three public API cases each; own lock resolved only accepted external package identities. Linux job 332 s, Windows 429 s. No worker/native fallback/CAD, tag or distribution. Restore fast and reconcile integrated parent documentation; no runtime source or dependency change.

Final fast [47326721382](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47326721382) passed; #100 squash merged at 85d791233d9266a029f3793414c9792ddb9527d9.

Artifact inspection: Linux and Windows reports each contain 115 accepted external package identities in the independent consumer lock. Both guest files match their recorded SHA-256. Linux raw guest 29,852,554 bytes, Windows 29,855,647 bytes. This is actual local Git-rev resolution, not a published tag or a precompiled Rust library.

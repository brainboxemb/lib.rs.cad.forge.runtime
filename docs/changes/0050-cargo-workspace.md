# Change 0050 — One Cargo workspace and locked dependency graph

Issue [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95). Integrated in dev (8a437d28). Depends on Change 0049.

## Design
Keep the public root package and add the guest and host as workspace members, resolver 3, default member root for compatibility. Keep standard Cargo target/ as the one local build directory; retain separate codegen profiles only where required by existing qualified behavior (native dev/test, guest opt-level 1/panic abort, host opt-level 2). Target-specific WASM flags remain restricted to the WASM target. Use standard `cargo build/test -p ... --profile ...` for direct use, and keep only source preparation, ABI processing and qualification in Python. Never cache or distribute a second workspace merely to avoid normal Cargo dependency resolution.

Seed the root lock from the exact union of the three active accepted lock identities: 346 packages, no additions/upgrades. Eight shared entries differ in feature-selected dependency edges; normalize those edges and let actual Cargo --locked metadata/test determine whether the candidate is valid. If Cargo requires resolution changes, stop and inspect the delta; do not silently regenerate or upgrade locks. Remove old per-crate lock files and obsolete bootstrap-only lock profiles. Update inventories and guest manifests to describe the single lock and explicitly version their contract as needed. Current Remote pin remains unchanged until #179 and actual consumer acceptance.

## Acceptance
- Cargo metadata --locked succeeds with one workspace/lock; verify package identities/checksums equal the prior union, source pins unchanged.
- Standard native core tests and cross-platform actual guest/host builds, local examples and source/dependency inventories pass. Extended qualification preserves existing ABI, resource and CAD-policy fixture checks.
- Measure cold/warm builds; do not claim speed or release until measured and approved.

## Verification
[PR #97](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/97), [locked metadata CI 47320666922](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47320666922) passed both Linux and Windows: 73 Python tests and actual Cargo --locked metadata for six member/feature/target graphs. Cargo accepted the union lock without modification. Native and guest reported package counts match prior active graphs; host metadata sees one extra already-locked package due to workspace feature unification (not a new package identity). Actual local examples and extended gates still required.

[Actual local examples CI 47321074133](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47321074133) passed all five cases on both platforms. Cold workspace build wall time 985 s; Linux guest compile 190 s, Linux verify 556 s, Windows qualify 969 s. The new workspace identity initially missed the heavy Rust cache. This is a cold baseline, not a warm-build improvement. Restore fast; full extended remains required before main promotion.

Final fast [47323844195](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47323844195) passed in 45 seconds. PR #97 squash merged into dev 8a437d28.

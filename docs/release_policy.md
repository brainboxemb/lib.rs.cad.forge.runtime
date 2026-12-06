# Release policy

Status: proposed process for review under #83. No release is published by this document.

## Scope and versions
Use SemVer for the runtime, independent of CBPF (formerly Forge DEV) steps and change IDs. Pre-1.0 releases can be experimental; communicate incompatible API/ABI changes and distinguish qualified native-only, validation-only and generic CAD execution capabilities. A prerelease such as v0.1.0-alpha.1 is an example, not a reserved tag. Do not call a prerelease a production sandbox.

## Gates
1. Freeze a candidate on qualified main via a dev-to-main merge-commit PR. Run the exact required Linux/Windows runtime, WASM and consumer gates for the stated scope; record commit and evidence URLs.
2. Confirm project and third-party rights, notices and redistribution terms (see [LICENSES](../LICENSES/README.md)). No binary or bundled source release until resolved. CBPF (formerly Forge DEV) licensing is explicitly UNKNOWN for now. This does not block ordinary development, internal inventories or branch promotion; it does block claiming redistribution rights for bundled Forge. Upstream source licensing is tracked in [CBPF #359](https://github.com/brainboxemb/lib.py.cad.cbpf/issues/359).
3. Review compatibility and select the release version explicitly. Change the single root Cargo.toml workspace.package.version and corresponding local package identities in Cargo.lock together. Member manifests inherit the version; preserve dependency/source pins unless separately approved. The Git tag must match the common version.
4. Move relevant Unreleased entries to a dated CHANGELOG section, verify exact tag target and artifact checksums. Create an immutable version tag and GitHub release only after maintainer approval. Do not republish altered artifacts under the same tag.
5. Consumers update their version and immutable commit/guest pin deliberately, then independently qualify the actual pair.

## Release metadata

Root Cargo.toml workspace.package is the one runtime release version and common package metadata. workspace.dependencies contains the direct exact dependency declarations; member manifests select their own features. No separate version files or dist branch.
Record runtime version and commit; CBPF (formerly Forge DEV) step and commit; RustPython version and revision; Rust toolchain; Wasmtime version; source and patch inventory; lock SHA-256 values for each build target; guest checksum and ABI/version; supported platforms and validated operations; known restrictions; qualification links; artifact filenames and SHA-256; included notices. A separate consumer build can continue pinning an exact commit corresponding to the published version.

## Generate the source inventory

From the intended checkout:

```sh
python -m pip install -r requirements-build.txt
python modules/ci/run.py --profile release-inventory
```

This produces build/release-inventory.json, with exact Git revision, source and license input hashes, one workspace lock hash and all member manifest hashes, package identities and expected validation export names. It reads immutable Git objects and does not build, authorize, package or release anything. The locked package list includes optional and platform-specific dependencies. The release still needs a reviewed license/SBOM inventory for the actual targets, actual guest and artifact hashes, and independently qualified evidence bound to the release revision.

## Dependency license review

Run `python modules/ci/run.py --profile dependency-licenses-platform` on Linux and Windows. This produces build/dependency-licenses.json for six selected feature/target graphs using locked Cargo metadata. Check actual notice texts and license compatibility separately; the report includes build/dev dependencies and does not determine the contents of a linked binary.

## Distribution
Use immutable Git tags on qualified main as the default Rust source distribution mechanism. Consumers choose a tag or exact commit and commit their own Cargo.lock; this does not distribute precompiled Rust libraries. Do not introduce a dist branch or custom registry unless a demonstrated need arises. Git-tag consumption must be qualified with the actual frozen source preparation and multi-crate layout. Separate a versioned guest artifact from source distribution; no bundled Forge publication while licensing remains UNKNOWN. See [Rust repository standard](rust_standard.md).

The root crate is currently publish=false. Start with GitHub source release and explicit build instructions only after licensing is clear; choose WASM/host artifacts when their reproducibility and distribution terms are qualified. Crates.io publication is a separate decision. Release automation must consume an exact tag/commit and reviewed manifest, not a moving branch or cached qualification report. Never bypass required gates to create a release.

## Ordinary Cargo consumer (qualified scope to be recorded)

Once an approved version exists, a consumer can select its immutable Git tag or full commit revision for the root contract and host library. Example using placeholders, not published tags:

```toml
[dependencies]
forge-runtime = { git = "https://github.com/brainboxemb/lib.rs.cad.forge.runtime", rev = "<qualified-commit>", default-features = false }
forge-wasmtime-probe = { git = "https://github.com/brainboxemb/lib.rs.cad.forge.runtime", rev = "<qualified-commit>", default-features = false }
```

The host package name is transitional. The trusted guest is a separate build artifact; neither dependency builds it or distributes frozen Forge sources automatically. The temporary native interpreter feature still needs checkout-local source preparation and is outside this direct Git consumer contract. A local Git smoke test is not a published tag, network release or production CAD authorization. Commit the consumer's own Cargo.lock; release qualification must check its actual resolved graph and guest identity.

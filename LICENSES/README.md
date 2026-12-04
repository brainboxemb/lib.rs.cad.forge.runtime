# Third-party notices and release audit

The root MIT license applies to project-owned Forge Runtime code only. Frozen sources and Cargo dependencies retain their original terms.

- RustPython: exact upstream [LICENSE](https://github.com/RustPython/RustPython/blob/a38bf3b54f78e3346f5a64e8b1201caeea4cc14b/LICENSE) from the pinned interpreter revision, retained in [RustPython-MIT.txt](RustPython-MIT.txt).
- Python standard library: retain the exact upstream [Lib/PSF-LICENSE](https://github.com/RustPython/RustPython/blob/a38bf3b54f78e3346f5a64e8b1201caeea4cc14b/Lib/PSF-LICENSE) in [Python-PSF.txt](Python-PSF.txt). Individual imported files may have additional copyright and license requirements. Review the complete frozen inventory and document the local portability modifications in patches/rustpython/portable.json before redistribution.
- Forge DEV Step0077: the pinned commit b54cb6c0c267fe2c4a6695e985156bc78d1f9f34 has no LICENSE/NOTICE/COPYING file in its tree, and its pyproject.toml does not declare a license. Confirm explicit licensing of the frozen Forge source with its maintainer before distributing it. Tracked upstream in [Forge DEV #359](https://github.com/brainboxemb/lib.py.cad.forge.DEV/issues/359).
- Wasmtime and remaining Cargo dependencies: audit the exact resolved locks for each target, preserve notices and include them in distributed packages. Use the release inventory profile to enumerate package identities. Lock entries are a superset, not a platform-specific binary SBOM or a license grant.

This is an initial source attribution inventory, not a complete binary distribution license audit. Release remains blocked on the remaining checks in [#83](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/83).

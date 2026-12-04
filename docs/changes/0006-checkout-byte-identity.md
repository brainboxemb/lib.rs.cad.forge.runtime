# Change 0006 — Cross-platform checkout byte identity


## Motivation

Qualified Native run 46921703050 produced identical resolved registry/git dependencies, upstream source blobs, compatibility patches and 11 CPython IR references on Linux and Windows. The three local frozen _forge_runtime Python files and committed lock bytes differed only in checkout line endings (CRLF versus LF). This is not a runtime correctness failure, but it makes byte-level provenance across operating systems harder to compare.

## Scope

- Set repository text checkout to LF with .gitattributes, leaving binary files unaffected.
- Assert LF bytes in the build inputs, Rust sources and local Python modules used for frozen runtime generation. No dependency or semantic source change.
- Requalify full Linux runtime then Windows using the existing preview profile. Compare source evidence, Cargo.lock SHA-256, 11 IR references and strict diagnostics. No WASM claim.
- Keep the currently qualified Remote consumer pin 9ae31c5 unchanged through its active preview qualification. Subsequent consumer migration to a permanent-lane revision is a separate approved milestone.

This is a bounded reproducibility follow-up after the Native foundation was merged into main, not a prerequisite for the existing preview.

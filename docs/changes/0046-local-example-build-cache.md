# Change 0046 — Reuse local example build targets

Issue [#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90). Status: candidate, qualification pending.

## Motivation
The standalone developer manual used Cargo's default target directory for the direct Wasmtime example, while the actual qualification builds the same host in .cache/wasmtime-probe-target. Following both instructions on a local PC could compile the same heavy dependencies twice.

## Design
Use Cargo's explicit --target-dir argument in the manual and in the actual example smoke gate. Both point to the existing host target, not a second compilation cache. Prepare the trusted guest once per runtime/source change and reuse it for model edits. Ignore default target directories for all experimental crates to avoid accidentally tracking generated files. No runtime, ABI, guest trust, lock or dependency changes.

## Acceptance
Linux and Windows local-examples smoke gate still runs all five actual native/WASM cases with the shared target path. Restore fast after qualification. Do not claim a measured local-PC wall-time reduction without a same-machine comparison; eliminating the unintended duplicate target directory is the specific change.

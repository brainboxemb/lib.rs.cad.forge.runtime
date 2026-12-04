# Change 0046 — Reuse local example build targets

Issue [#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90). Status: Linux and Windows example qualification passed; final fast gate pending.

## Motivation
The standalone developer manual used Cargo's default target directory for the direct Wasmtime example, while the actual qualification builds the same host in .cache/wasmtime-probe-target. Following both instructions on a local PC could compile the same heavy dependencies twice.

## Design
Use Cargo's explicit --target-dir argument in the manual and in the actual example smoke gate. Both point to the existing host target, not a second compilation cache. Prepare the trusted guest once per runtime/source change and reuse it for model edits. Ignore default target directories for all experimental crates to avoid accidentally tracking generated files. No runtime, ABI, guest trust, lock or dependency changes.

## Acceptance
Linux and Windows local-examples smoke gate still runs all five actual native/WASM cases with the shared target path. Restore fast after qualification. Do not claim a measured local-PC wall-time reduction without a same-machine comparison; eliminating the unintended duplicate target directory is the specific change.

## Verification
[Run 47312878339](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47312878339) passed all five actual local example invocations on both Linux and Windows with the shared Cargo target directory. Wall time 247 s; exact head `62d500cc47cf779a3e34cf89e09b28881977187c`. Restore fast. No same-machine local speedup claimed.

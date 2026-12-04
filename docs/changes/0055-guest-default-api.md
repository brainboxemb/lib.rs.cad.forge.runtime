# Change 0055 — Make the reusable source guest the default build

Issue [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95). Candidate, independent follow-up to promotion #102; do not merge while that promotion qualifies.

## Motivation
After moving the guest into a regular crate, its default feature selection still builds the historical bundled-fixture ABI and requires generated fixture sources. Ordinary library builds should use the current bounded source-validation ABI. Fixed mode exists solely for qualified independent AST, portability, resource/prelude and legacy staged regressions.

## Design
Default Cargo feature is source-input (zero-import syntax/IR guest). Explicit fixed-fixtures feature is mutually exclusive with source-input; reject both/neither. Existing staged-callback feature is used only with an explicitly selected source or fixed mode. Keep all existing ABI symbols, runtime implementation, source/dependency pins and security boundaries. Build current validation via normal default guest configuration. Historical fixed-mode gates select --no-default-features --features fixed-fixtures (or fixed-fixtures,staged-callback). Move Node parity runner and generated bundled case data into guest tests/qualification. Compile fixed-only resource prelude and fixture selection only for fixed mode. Retain all original full-gate cases for now; do not infer resource equivalence from source parity. Do not repin consumers.

## Acceptance
- Default metadata and actual guest validation expose exactly the existing zero-import source check ABI, with no fixture data required. Fixed and staged gates remain independently qualified with explicit features.
- Unit tests cover manifest and harness boundaries. Source inventory resolves workspace metadata with the unchanged lock. Actual Linux/Windows local examples, full extended gate, and direct consumer proof as appropriate before promotion.
- No dependency upgrade, release or change to permission limits. Record measured build times; no claimed speedup solely from changing default features.

## Verification
[PR #103](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/103), [release inventory CI 47327455918](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47327455918) passed 83 Python tests and actual one-lock/three-member source inventory with workspace-inherited metadata. Actual default/explicit fixed and staged guest compilation follows. No release authorization.

[Extended CI 47327657395](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47327657395) passed both platforms. Linux job 523 s, Windows 286 s. The actual default source guest, explicitly selected fixed/staged regressions and worker passed. Next targeted local examples exercise public standalone callers with the default guest; restore fast after that. No dependency or consumer pin change.

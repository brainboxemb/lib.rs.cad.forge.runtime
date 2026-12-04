# Exact JSON floating-point decoding — isolated candidate

Refs #125. Change 0069 (#138) is reserved independently; this branch starts from the qualified Change 0068 dev baseline.

## Problem and evidence

The actual modular catalog experiment initially failed exact IR equality on two repeated coordinate leaves per variant. The isolated feature experiment at 57feb1b7521a9b5ef94fe29418c530ff116f97a3 passed Ubuntu and Windows in [47397909314](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47397909314). Both logs report the exact binary64 bits c02df68f5c28f5c2 for decimal -14.981562499999999; both original Center Coupler variants passed the existing exact comparison. No model or tolerance change.

## Contract

Enable the existing locked serde_json float_roundtrip feature consistently across the workspace. JSON decimal parsing must preserve correctly rounded finite binary64 values; do not introduce CAD-specific rounding or geometry tolerance. Keep dependency versions, Cargo.lock, source pins, transport bounds and permissions unchanged.

## Acceptance

Add a generic independent regression for decimal decoding and serialization roundtrip, including the observed value, adjacent floats, normal/subnormal boundaries and finite extremes. Run fast and retained extended regression; check independent consumer behavior and lock identity. Re-run real modular model qualification on the final combined project branch before adoption. Keep helper runtime source-location acceptance separate (Forge DEV #411). No native CAD acceptance or consumer pin change.

Numbered integration is deliberately deferred until Change 0069 is on dev. The first fast gate 47443848538 correctly rejected the missing 0069 predecessor; do not weaken that contiguous numbering check. This draft candidate may be independently qualified, but must restore the next numbered change and index entry before merging.


## Qualified candidate evidence

Fast [47444151575](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47444151575): 93 Python infrastructure tests, 17 Rust library tests, 2 exact numerical regression tests. Retained extended [47444325659](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47444325659) passed Ubuntu and Windows on 8604075f13ae3689980080b53f37d298f1aeb66c, including 26 native runtime tests and 11 actual serial validation-worker cases with recovery on each platform. Independent public Cargo consumer [47445155943](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47445155943) passed both platforms at ca14ca0d2d4f9d8540fa80836f803d7cfef6c19a (only temporary branch-local workflow added), three validation and nine execution cases including actual binary64 request/reply callback roundtrip. Restore fast. Cargo.lock remains identical; no source pin or consumer change. Numbered integration and exact post-rebase qualification still wait for Change 0069 #138.

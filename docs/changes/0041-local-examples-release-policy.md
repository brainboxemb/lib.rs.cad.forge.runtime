# Change 0041 — Local example applications and release policy

Issue #83. Status: proposed implementation, qualification pending.

## Motivation
A developer should be able to give the runtime a model.py file without Forge CAD Remote, the GUI, or a SolidCraft installation.

## Design
Provide a small native Cargo example (explicit trusted-local opt-in) and a direct Wasmtime library example using the locally built zero-import guest. Both return JSON and distinct input/runtime versus model outcomes; neither delivers geometry. No new dependencies, runtime implementation, or product executable. Add focused local-examples CI profile and a five-case smoke test. The direct host example is experimental until the public host library migration; trust only guest bytes built from this checkout.

Document SemVer release metadata, gates and remaining licensing blocker. No actual release/tag or consumer repin.

## Acceptance
- Windows and Linux smoke builds compile both examples and exercise valid/invalid source and syntax versus IR.
- Retain locked dependencies, zero-import guest policy and native trusted-only rule.
- Manual instructions use real paths and commands; release policy explicitly separates qualified experimental release from production scope.
- Restore fast profile after targeted qualification.

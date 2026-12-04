# Separate validator and qualification harness (#75)

Preparation for #73 and Remote #157. Keep the existing public SourceValidator and qualification entry point, guest ABI, limits, dependency locks and worker behavior. Move only fixture/reference IO, report writing and the existing lower-level qualification canaries into the dedicated source_input/qualification.rs child module. The child retains access to the private ABI harness so no new public runtime internals are exposed. The moved run, qualify and input_denials bodies must remain byte-identical. No production architecture or consumer grants change.

Acceptance: actual wasmtime-source-input profile, all existing source/IR, syntax, ABI, resource and recovery cases. Record exact head and evidence before acceptance. No claim of actual CAD, GUI or Windows product qualification from this gate.

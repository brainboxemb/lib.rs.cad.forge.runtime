# Change 0034 — Separate validator and qualification harness (#75)

Introduced in [commit ea55cf07](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/ea55cf07). Original file: `validator-qualification-module.md`.

Preparation for #73 and Remote #157. Keep the existing public SourceValidator and qualification entry point, guest ABI, limits, dependency locks and worker behavior. Move only fixture/reference IO, report writing and the existing lower-level qualification canaries into the dedicated source_input/qualification.rs child module. The child retains access to the private ABI harness so no new public runtime internals are exposed. The moved run, qualify and input_denials bodies must remain byte-identical. No production architecture or consumer grants change.

Acceptance: actual wasmtime-source-input profile, all existing source/IR, syntax, ABI, resource and recovery cases. Record exact head and evidence before acceptance. No claim of actual CAD, GUI or Windows product qualification from this gate.

## Evidence

Exact head `43518dc793b13f4d19fb2d7dec363371ff3c2b37`, Linux run [47296452620](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47296452620), job 144917205924, artifact 15820749907: aggregate green. Logs confirm 57 dynamic source cases, ten syntax-only cases and the existing ABI rejection unit; profile retains resource/limit/recovery assertions. No source or lock change after this gate; restore routine fast selection. This is a validation-only gate, not real CAD execution or product acceptance.

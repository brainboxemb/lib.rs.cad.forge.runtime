# Change 0057 — Standard Cargo consumer footprint evidence

Refs [#90](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/90), [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95). Candidate, independent of Change0056.

## Motivation
Existing artifacts show a 28.47 MiB guest, but do not distinguish compiled host libraries, external dependency outputs, and the final independently linked consumer. The rust-cache ZIP is neither of those. Measure the actual conventional Git consumer graph, not the entire shared target directory (which also contains unrelated profiles and guest variants).

## Design
Keep the same locked independent Cargo Git/rev consumer, profile, dependencies, guest identity and three actual test cases. Capture ordinary Cargo metadata and `cargo build --message-format=json-render-diagnostics` compiler-artifact records. Resolve the exact consumer executable from the Cargo record, run it against the existing qualified guest, and collect unique library output sizes by package identity using metadata. Separate runtime member outputs, external package outputs and consumer executable bytes. Only report outputs listed by Cargo in this invocation (including fresh artifacts); exclude build-script executables, other profiles and unrelated target files. Logical file lengths are not disk allocation, compressed cache size, or linked executable contributions. Do not introduce any custom cache or distribution system.

## Acceptance
- Unit tests cover duplicate artifact paths, different package identities, fresh artifacts, and rejecting missing or ambiguous consumer executable and runtime libraries.
- Actual independent Git consumer qualification on Linux and Windows reports nonzero member library sizes and external output bytes, with all prior identity and functional gates intact.
- Fast and extended gates do not gain another build. Collect sizes as part of the existing opt-in Git consumer profile. No release or repin.

## Actual qualification
[CI 47332884968](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47332884968), Linux artifact 15840775824 and Windows artifact 15840928254. Both actual consumers passed all three public API cases; independent locks retained 115 accepted external package identities each. The initial candidate run 47332527732 failed before compilation because Change0057 preceded the integrated Change0056 index; reconciled without changing source/dependency pins. The rerun passed both platforms. Artifact inspection:

| Actual Git consumer compiler output | Linux | Windows |
| --- | ---: | ---: |
| forge-runtime .rlib | 429,886 B | 477,014 B |
| forge-runtime .rmeta | 135,959 B | 135,477 B |
| forge-wasmtime-probe .rlib | 997,766 B | 1,310,822 B |
| forge-wasmtime-probe .rmeta | 48,252 B | 47,833 B |
| External library output (logical bytes) | 562,580,885 B (536.52 MiB) | 566,350,955 B (540.11 MiB) |
| Unique external output files | 193 | 198 |
| External package identities with library output | 91 | 91 |
| Final linked consumer executable | 20,296,048 B (19.36 MiB) | 14,071,296 B (13.42 MiB) |

The separate verified guest remains ~28.47 MiB. Largest external outputs include cranelift-codegen (84.78/88.94 MiB), cranelift-assembler-x64 (52.53/52.56 MiB), wasmtime-environ (38.89/40.24 MiB) and pulley-interpreter (36.48/36.98 MiB). These are sums of Cargo-reported output file lengths, including separate metadata; they are neither disk allocation, compressed cache size nor individual contributions to the final executable. Restore fast for integration; no release or consumer repin.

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

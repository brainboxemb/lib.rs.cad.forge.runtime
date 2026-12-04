# Development plan

Leading development roadmap lives on dev (or an explicitly identified active track); a main copy is a stable snapshot. GitHub issues track work, [changes](changes/README.md) track design, [log](log.md) tracks history. Status is scoped to the integrated development baseline, not a release claim.

| Milestone | Status | Acceptance / dependencies |
| --- | --- | --- |
| Rust standard and architecture consolidation (#95) | Crate relocation integrated; one workspace qualified with actual local examples | Host harness/shared metadata and narrative-only CI (#98/#99) integrated; independent Git consumer (#100) integrated; validate actual docs-only PR, measure warm builds and promote, warm cache measurements, direct consumer qualification and main promotion |
| Native shared contract / pinned sources | Integrated, trusted preview | Locked native parity, diagnostic and host tests; retain until WASM migration |
| WASM bootstrap, bounded source and validation | Integrated experimental | Zero-import syntax/IR, resource and recovery gates, Linux/Windows worker acceptance |
| Repository usability (#83) | In progress | Core docs, examples, source/dependency inventory and UNKNOWN status on main (#92); remaining notice review |
| Generic named WASM callback (#73/#79) | Experimental bridge integrated | Version-bound allowlist/schema, ownership, deadlines, malformed reply/ABI negatives; no model-specific production policy |
| Public host library (#73, Remote #157) | In progress | Separate reusable host/validation from test harness, compare process containment, qualify direct consumer |
| Real CAD generic execution | Pending | Same ForgeScript path for Box/parameters/holes/sketch/extrude/booleans; independent geometry, rollback and publication gates |
| Plugin migration | Pending | Current WIT version, command grants, resource and rollback acceptance |
| CI performance (#90) | Measured baseline, shared source cache, local target reuse integrated; further custom optimization subordinate to #95 | Preserve all gates, investigate cold main promotions and exact evidence reuse |
| Versioned releases (#83) | Source and dependency metadata inventory qualified; publication blocked | Qualified scope on main, SemVer/tag, compatibility and source/guest identities, notices, reproducible artifacts; explicit release authorization; upstream Forge license UNKNOWN ([#359](https://github.com/brainboxemb/lib.py.cad.forge.DEV/issues/359)) |

Use focused fast CI for documentation/core work, targeted runtime and extended gates for integration and promotion. Linux/Windows scope and exact evidence must be recorded; do not infer general security or production support from fixture success.

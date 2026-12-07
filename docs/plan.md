# Development plan

Leading development roadmap lives on dev (or an explicitly identified active track); a main copy is a stable snapshot. GitHub issues track work, [changes](changes/README.md) track design, [log](log.md) tracks history. Status is scoped to the integrated development baseline, not a release claim.

| Milestone | Status | Acceptance / dependencies |
| --- | --- | --- |
| Rust standard and architecture consolidation (#95) | Standard workspace, host library, Git consumer and narrative CI on main #102; current default guest on dev #103 | Shared cache policy and footprint #105 qualified; preserve standard infrastructure; no speculative performance work; preserve independent consumer gates |
| Native shared contract / pinned sources | Step0103 #146/#148 on dev and main; exact paired consumer green | 61 independent references; native trusted preview only until WASM migration |
| WASM bootstrap, bounded source and validation | Integrated experimental | Zero-import syntax/IR, resource and recovery gates, Linux/Windows worker acceptance |
| Repository usability (#83) | In progress | Core docs, examples, source/dependency inventory and UNKNOWN status on main (#92); remaining notice review |
| P0 Consumer contract (#73, Remote #123/#157) | Qualified Linux/Windows; #118 on dev, #119 on main | [API](api.md), [observability](observability.md): one generic host interface, no CAD registry or effect types; independent Cargo consumer, exact guest pairing, real event/trace/probe evidence on Linux/Windows; exact main `24351490` qualified Linux/Windows 47389575738; Remote migration pending |
| Unified guest (#182) | Focused ABI 4 Linux/Windows qualification green, retained extended regression green | One guest, one compiled host; exact stable pairing and Remote actual CAD acceptance before retirement of compatibility routes |
| P1 Legacy removal (#123) | Pending consumer migration | Remove CAD-specific policies and old modes from regular library; preserve useful qualification cases in tests/history; no feature-by-feature runtime work |
| Real CAD generic execution | Pending | Consumer-owned generic handler; existing Forge examples are qualification only; real CAD, rollback and publication gates in consumer |
| Resource headroom (#120) | Eight S85 recorded construction replays qualified Linux/Windows; actual CAD and larger models pending | Keep existing limits; measure fuel, time, callback count and message sizes before proposing any ABI change; coordinate real CAD with Remote |
| Request headroom (#127) | Changes 0066/0067: stable main and exact consumer qualification complete | Default and legacy behavior preserved; native RPC qualification in Remote remains |
| Negotiated transport / full images (#137) | Changes 0069/0070 and S103 exact consumer pair qualified Linux/Windows | Full native image retrieval / host artifacts Remote #236, explicit exact paired gate before pin |
| Transport diagnostics (#131) | Change 0068 qualified Linux/Windows; Linux generic WAT tests passed | Additive declared sizes, effective limits and rejection categories; no quota/permission change |
| Multi-file source (#125) | Sole ABI 3 and shared static project preprocessor combined qualification green Linux/Windows (#172) | Integrate DEV/MAIN; Remote actual CAD and owner acceptance; helper runtime location #411 remains open |
| Plugin migration (plugin #9) | Design only | Shared guest/source runner, thin WIT adapter, current WIT version, command grants, component size/resource and rollback acceptance |
| CI performance (#90) | Standard cache, narrative scheduling and native partitions qualified; warm extended 334 s | Main #108 qualified; #107 dev and main cache warm passed; #109 comparison completed and closed without merge. Prioritize functionality; preserve all gates |
| CBPF upstream migration (#156/#158) | Canonical locator and S107 package migration candidate | Qualify the exact S107 `cbpf` snapshot, retained independent references, replay and ABI1/2 pairing; preserve historical pins and hand off only an accepted consumer revision |
| Versioned releases (#83) | Source and dependency metadata inventory qualified; publication blocked | Qualified scope on main, SemVer/tag, compatibility and source/guest identities, notices, reproducible artifacts; explicit release authorization; upstream Forge license UNKNOWN ([#359](https://github.com/brainboxemb/lib.py.cad.cbpf/issues/359)) |

Use focused fast CI for documentation/core work, targeted runtime and extended gates for integration and promotion. Linux/Windows scope and exact evidence must be recorded; do not infer general security or production support from fixture success.

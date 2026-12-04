# Rust repository standard

Approved direction 2026-12-04, [runtime #95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95), [Remote #179](https://github.com/brainboxemb/tool.cad.forge.remote/issues/179). Based on the maintainer-supplied "Rust library: repo- en CI-plan" and start package; adapt to our actual native/WASM and Windows constraints.

## Objectives
1. Efficient local and CI development: ordinary edits rebuild our code, not unchanged dependency graphs. Measure actual compilation, linking, execution and wall time separately.
2. A clear release structure: immutable version tags on qualified main; independent consumer compatibility; no unapproved publication.
3. A small modular codebase and documentation: no historical experiments on main, tests separate from reusable runtime, one current plan and handoff on dev.

## Target structure
Use Cargo workspace/lock and standard commands as the default. Keep the existing root forge-runtime contract compatible until consumers migrate; regular guest/host crates under crates/ are the intended direction. A single workspace is preferred, but distinct target/compiler/profile requirements still produce distinct dependency builds. Move host/guest test harnesses to normal integration tests and examples. Keep the native interpreter trusted-only during migration. The existing fixed/staged cases must remain meaningful regression tests until replaced by equivalent current ABI/policy coverage.

## Build and cache
Use Cargo build/test/fmt/clippy/doc/package as appropriate; one cross-platform entrypoint only where source preparation or multi-target qualification requires it. Do not invent a second Cargo build system. Standard Cargo target reuse locally; Swatinem/rust-cache in Actions with workspace crates and Cargo tools excluded and cache saved only on successful jobs; sccache only when measurement demonstrates a need. No Git cache branch or bespoke binary dependency distribution. A separately built WASM guest is a legitimate artifact, not a Cargo cache. Maintain exact source blob verification and locked dependencies; do not silently update local locks. Keep workflows thin and shared with Remote, select risk-appropriate gates with a required aggregate result. Narrative-only changes should not launch heavy native/WASM qualification or cancel an active full dev qualification; changes to actual build/policy/security inputs must still be tested. Main promotions should not repeat equivalent evidence when exact trusted identity can be established; fail closed until the mechanism is qualified.

## Releases
Source distribution via immutable Git tag or rev, with consumers committing their own lock. No dist branch by default. Rust source tags do not avoid compilation. Prebuilt WASM guest artifacts require explicit ABI, SHA, source/dependency/toolchain identity, qualified consumers and distribution rights. Forge DEV licensing UNKNOWN; do not infer rights. See [release policy](release_policy.md).

## Documentation
Main is the stable snapshot, dev is the source of truth for active development; an active temporary track may be named in dev handoff. Main AGENTS points to dev; do not update main plan independently. README is orientation, design describes architecture, developer manual is commands, plan is forward work, handoff is current state, log is historical evidence, numbered changes record decisions and acceptance. Avoid duplicating these documents.

## Migration order
- Record this standard and retire the obsolete fixed-source bootstrap crate once dependency/consumer audit confirms it is not used.
- Move current guest and host crates to regular locations; retain exact dependency and ABI behavior; coordinate consumer path migration separately.
- Consolidate workspace lock and profiles using Cargo, check exact previous package identities and all supported targets; no silent updates. Existing native/guest/host locks have 279/279/116 entries; a preliminary union of active locks has 346 identities and 8 shared entries with differing feature-selected dependency edges. Do not simply concatenate lockfiles.
- Move test harnesses out of library code; remove redundant historical routes only when equivalent coverage is established.
- Simplify controller/profile selection and CI shared with Remote; measure cold/warm cache size and wall time. Keep current gate until replacement qualifies.
- Qualify normal tag/rev consumer and separate guest artifact; retire compatibility only after migration.

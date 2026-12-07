# Changelog

All notable changes to the shared Forge runtime are recorded here. No published production release yet.

## [Unreleased]

- Candidate ABI 4 shares one compiled Wasmtime guest for source/project validation and execution. Validation uses no CAD handler; ABI 3 and the zero-import validator remain compatible during qualification (#182).

### Documentation
- Use the renamed CBPF upstream repository for immutable source and replay retrieval; retain the exact Step0103 `forge` package bytes, consumer pins and redistribution restriction (#156).
- Establish a numbered change index, separate agent handoff, roadmap, design and developer manual (#83).
- Add MIT licensing for project-owned source; retain pinned RustPython and PSF notices. Upstream Forge rights and release packaging audit remain separate.
- Add reproducible source/lock inventory and target/feature dependency license review reports (#83).

### Added
- S107 CBPF candidate: embed the renamed `cbpf` package from the exact first stable snapshot; migrate Runtime-owned source imports and retain every independent IR expectation and recorded connector trace. Existing immutable S103 pins remain unchanged (#158).
- Negotiated execution ABI 2 with configurable complete JSON transport, default 256 KiB request / 4 MiB reply, reusable guest buffer and separate matching artifact build. ABI 1 defaults and old request opt-in retained (#137).
- Add effective transport limits, untrusted declared callback lengths and fixed rejection categories to existing metadata events without changing counters or authorization (#131).
- Explicit request-size opt-in for the public execution facade, retaining the 4 KiB default and legacy cap, with unchanged reply/other quotas (#127). No release or consumer pin change.
- Public backend-neutral execution facade (`execution` feature), typed command handler/run report, live correlated host events, bounded payload capture and actual Python/Forge transport probe; old CAD-specific interfaces compatibility-only (#73). No native CAD acceptance or publication authority.
- Extend the experimental generic named policy with literal mm declarations and confirmed direct references in Box and Sphere, retaining symbolic identity and existing resource boundaries (#73/#64). No real CAD or publication permission.
- Experimental generic named staged callback with one Wasmtime host lifecycle, reviewed version-bound Box/Sphere/measure grants and actual Forge source/synthetic CAD qualification (#73). No actual CAD or publication permission.
- Qualify ordinary Cargo Git/rev consumption of the root contract and reusable host library with a separate trusted guest, independent lock and three actual validation cases on Linux/Windows (#95). No compatibility worker required for this isolated validation route.
- Standalone local native compile and direct isolated WASM validation examples; no CAD dependency (#83).
- Experimental top-hole mode for literal rectangular plates: up to eight separated through holes or 90-degree countersinks, with analytic measurement and no publication (#71).
- Explicit experimental staged length-parameter callback mode; typed declarations and Box references, with publication still denied (#64).
- Experimental typed literal length declarations and direct-reference Box decoding; no additional CAD callback authority yet (#64).
- Reusable experimental Wasmtime host and typed CAD callback adapter boundary, shared by existing WAT and Forge Python gates (#50).
- Experimental zero-import WASM source-input ABI using the shared frozen Forge VM; host-provided in-memory source, no CAD or production execution permission (#48).
- Opt-in fixed Forge Python staging callback experiment under Wasmtime, with shared restricted ABI and synthetic peer (#41); no actual CAD or arbitrary-source execution.
- Fixed Wasmtime staging callback ABI qualification with bounded memory, synthetic peer, and shared exact Box transaction policy (#39). Fixed WAT only; no Python or actual CAD callback.
- Fixed post-bootstrap Python resource qualification in Wasmtime: fuel, epoch, memory limiter and recursion outcomes with fresh-store recovery (#33). Experimental Linux scope only.
- Fixed Python capability-denial qualification under Wasmtime: seven host-access probes and independent filesystem/socket assertions, preserving all 40 reference cases (#31). Linux experimental scope only.
- Fixed WASM diagnostics, Unicode and bounded output (#26), plus isolated Wasmtime 48.0.10 Linux qualification against all 40 reference cases and five engine resource/import canaries (#28). No arbitrary-source or production sandbox claim.
- Isolated fixed-source WASM bootstrap and 32-case Forge Step0056 IR parity experiment (#22, #24). Separate locks and explicit profiles; no production sandbox or arbitrary source execution.

### Changed
- Qualify CBPF Step0117 with explicit native host path policy; preserve independent fixtures, embedded isolation, ABI and permissions (#179, CBPF #611).
- Split Python tooling into owned build, CI, verification and release modules with explicit local package dependencies and module tests; enforce shared Ruff and definition-order conventions while retaining the existing consumer checkout launcher (#151).
- Freeze Forge DEV Step0103: 205 modules and 61 independently checked model references, preserving all prior fixtures and adding eight model/IR pairs. No transport permission or dependency changes (#143).
- Preserve correctly rounded binary64 values in JSON decoding using the existing locked serde_json feature; exact transport regression (#125).
- Freeze accepted Forge DEV Step0085: Revolve, Loft, composed Hole and ordinary dimensional literal inference; preserve prior source/IR references and qualify new cases (#111). Isolated model validation only, not real CAD publication.
- Consume the exact historical Forge DEV Step0077 root snapshot instead of legacy step-directory paths; frozen Python and fixture bytes unchanged (#111).
- Enable standard Wasmtime parallel module compilation using explicitly reviewed Rayon/Crossbeam lock additions; existing Wasmtime, RustPython and all prior dependency identities remain unchanged (#90). Preserve guest execution limits and ABI.
- Consolidate the regular guest/host and root contract into one Cargo workspace and lock, inherit package versions and direct dependency declarations, and separate qualification harnesses from the reusable library surface (#95).
- Make the current zero-import source-input guest the default Cargo guest build; historical fixed-fixture mode is explicit and mutually exclusive (#95).
- Retire the obsolete standalone WASM bootstrap and relocate active guest/host crates under crates/ without changing their package names, ABI or retained locks (#95).
- Freeze Forge DEV Step0077, retaining existing fixture blobs and adding eight qualified upstream models; experimental native/WASM gates passed, consumer migration remains separate (#54).
- Experimental zero-import WASM syntax-only check: compile authored Python without executing it, report compiler diagnostics separately from Forge model evaluation (#55).
- Extract the zero-import source validator as a reusable serial Wasmtime host interface (#55).
- Freeze Forge DEV Step0063 Enum/IntEnum component inputs; native Linux/Windows and fixed WASM resource gates qualified (#45).
- Freeze Forge DEV Step0062 including composite TOP and independent Bolted Flange reference; native Linux/Windows and fixed WASM resources qualified (#43).
- Freeze Forge DEV Step0061 (158 Python modules, 36 IR pairs), native Linux/Windows and fixed WASM resource qualification (#37).
- Upgrade frozen Forge DEV to Step0056, including nullable embedded feature diagnostics, Hole and named-edge changes (#20).
- Upgrade frozen Forge DEV to Step0052 with native Hole and deferred face-reference fixes (#16).

- Frozen Forge DEV snapshot updated to Step0050, including curved and straight slots, new primitives and parameter publication (#13).

### Fixed
- Retry transient pinned-source transport failures with bounded backoff, without retrying content mismatches or changing exact source verification (#67).
- Enforce LF for tracked text files and validate local build input bytes, so frozen runtime source hashes and Cargo.lock are identical across native platforms ([#6](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/6)). Linux and Windows qualification passed in 46926392899.

## Initial native foundation — 2026-12-02

Qualified experimental native foundation, not a tagged release.

### Added
- Shared Rust interface for embedded Forge compilation and host execution, with structured diagnostics, independent CPython model parity and exact source/dependency provenance.
- Pinned frozen Forge and RustPython, shared native Linux and Windows runtime qualification, build profiles and developer documentation.

### Fixed
- Preserve original model source locations using the upstream RustPython parser correction.
- Repair Windows minimal host_env compilation without enabling ctypes; include the required upstream Windows codec modules in the frozen inventory.

Native qualification: run 46921703050. WASM/plugin migration and production release remain separate.

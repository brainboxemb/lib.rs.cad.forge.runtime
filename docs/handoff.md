# Agent handoff

Updated 2026-12-04. Read [plan](plan.md), [design](design.md), [developer manual](developer_manual.md), and [change index](changes/README.md). Historical evidence: [log](log.md) and individual change records.

## Accepted development baseline
- Forge DEV Step0077 at b54cb6c0c267fe2c4a6695e985156bc78d1f9f34; RustPython 0.6.1 development revision a38bf3b54f78e3346f5a64e8b1201caeea4cc14b, Rust 1.99.1, Wasmtime 48.0.10. Exact inventory and locks remain authoritative.
- Remote dev uses runtime d2d26fec4284ad60c4674bd5ce4b448c6ae57b93 at the audit checkpoint. Do not silently repin. Native trusted-only compatibility and separate WASM validation worker are still in use.
- Runtime changes through #74 are integrated in dev baseline 049efb2a018546155147e740ae599a8c75fcb3d3. The generic design is recorded, named callback and guest-only preparation are integrated experimental milestones, not a production CAD authorization. See changes 0037–0039 for scope.
- No published production release; verify current branch and CI status before claiming promotion.

## Next tasks
1. #83: documentation/numbering and project MIT are integrated (#84); local examples passed Linux/Windows (#86). Local examples and source inventory/PSF notice integrated (#86/#87). Main #88 completed at dbff7233; #89 dependency metadata and UNKNOWN source status integrated in dev 2e8420f0. #91 advisory budgets and shared verified source cache integrated; #92 main promotion in qualification. #90 next: trusted default-branch cache warming; keep fast and extended gates unchanged. Complete remaining per-file/dependency notice review and explicit release authorization when appropriate. Forge DEV source license is UNKNOWN; continue development and internal qualification. Redistribution decision is tracked in [Forge DEV #359](https://github.com/brainboxemb/lib.py.cad.forge.DEV/issues/359).
2. #73 / Remote #157: public reusable Wasmtime library, version-bound capability registry, generic named callbacks, independent integration and containment tests. No additional model-specific runtime modes.
3. Qualify generic actual CAD execution in Remote and current plugin WIT adapter. Retire temporary native/worker routes only after acceptance.
4. Publish versioned release only when scope, license and compatibility are approved and gates pass.

## Constraints
Use issue branches into dev by squash, dev into main by merge commit. Preserve immutable pins and evidence, no silent lock upgrades, no arbitrary native execution for untrusted code, no unqualified CAD publication. Update this handoff in place; do not append session logs.

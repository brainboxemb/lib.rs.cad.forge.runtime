# Development rules

- Read docs/plan.md, docs/handoff.md and the applicable change before implementation. main stable, dev active, short-lived work branches into dev by squash. No unqualified consumer pins or release.
- One portable runtime implementation, source inventory, stdlib compatibility patch set and diagnostics contract. Consumer-specific WIT, MCP, process, UI, permissions and transactions remain adapters. No patches to vendored Forge. Do not copy WASM deterministic entropy workarounds into native execution. The maintainer explicitly reconfirmed on 2026-12-03 that the shared WASM runtime is the final execution route for all ForgeScript source (local and Assistant); the native interpreter is a temporary trusted-only preview. Qualify host-provided source and bounded CAD callbacks incrementally before production authorization; never fall back to native for untrusted source. Keep a single portable runtime and consumer-specific WIT/Wasmtime/CAD adapters, not separate agent execution.
- No silent lock upgrades. Bootstrap once, commit verified Cargo.lock, use --locked. No weakening the existing diagnostic contract to pass a gate.


- Follow the Forge/CAD library pattern: root ci.yml is durable configuration (branches, roots, actions, profiles, runner prerequisites, cache and evidence). Root build.yml only selects the desired profile. Do not select by PR title. Workflow dispatch may explicitly override selection. Default build.yml is fast; Linux first and qualify other platforms only at meaningful checkpoints.
- Check measured fast and extended job wall times at each meaningful CI change. Record before/after evidence and cache misses in docs/ci_performance.md or the applicable numbered change. Keep performance budgets advisory; never skip required tests to meet them.
- Keep .github/workflows/ci.yml and .github/actions/build/action.yml identical between Runtime and Remote. Generic workflow supports configured Linux-first CI and independent explicitly selected runners; action resolves/setup/cache/run/publish only. Project-specific implementation belongs under modules/ci/src/buildctl, not inline shell. Run python modules/ci/run.py --dry-run or --profile fast. Keep public functions first, private helpers below.

## Module boundaries and independent tests

- Prefer a reusable library and ordinary modules. Keep runtime contract, guest/ABI handling, validation, capability policy and qualification fixtures independently testable; do not make a separate executable merely to avoid a consumer lock change. A native process boundary requires a concrete containment rationale.
- Forge DEV owns modeling semantics. Keep CAD commands transport-neutral and version-bound; do not add a new model-shaped transaction state machine merely to support another existing Forge operation. Explicit operation capabilities and safety checks remain mandatory, with geometry-specific expected values in qualification fixtures.
- Preserve independent contract/ABI/resource/diagnostic tests and all required consumer geometry/rollback gates. No general execution or publication authorization before its actual qualification.

## Autonomous continuation

- Continue through as many approved steps as possible in each work session. Do not stop just to report progress or request approval already granted. Inspect CI, diagnose and repair failures, run risk-appropriate gates, update evidence and proceed when qualified.
- While external tests run, use independent approved work without cancelling or bypassing the required gate. Stop only for a genuine user decision, missing access/evidence that cannot be resolved, manual acceptance, or execution limits. Clearly report remaining blockers and never imply unattended continuation.
- Keep consumer-facing instructions and developer documentation current; preserve exact qualified consumer pins until a new runtime revision has independently passed the appropriate gate.

## Milestone integration and PR size

- Plan bounded PRs around independently verifiable milestones (for example CI foundation, runtime contract, native qualification, platform repair, consumer adapter), not one PR for the entire roadmap or a PR for every small fix. Multiple related corrections may share the same PR while its acceptance gate is being resolved.
- When a milestone passes its agreed risk-appropriate gate, record the exact evidence and squash merge its short-lived branch into dev. Do not keep a qualified library foundation in draft merely because a different repository, a later feature or manual consumer acceptance is still in progress.
- Promote stable, qualified dev milestones to main via a separate merge-commit PR at meaningful checkpoints. Main can contain a clearly scoped Native-only experimental foundation before WASM/plugin support exists. A main promotion does not itself authorize a production release or publish an unsupported feature.
- Start the next milestone on a fresh short-lived branch from current dev. Keep immutable consumer pins reachable until consumers have deliberately migrated to an equivalent qualified permanent-lane revision. Never rewrite a qualified revision or change a consumer pin during an active qualification just to tidy history.
- Keep working through subsequent approved milestones within the session; merging is a checkpoint, not a reason to stop. If a later gate fails, isolate its correction from the accepted milestone instead of extending an already completed PR.

## Issue-driven development and changelog

- Record maintainer feedback, defects and features in normal GitHub issues before implementation. Group related changes in one issue with acceptance criteria and relevant reproduction/evidence.
- Create a short-lived branch from dev named `issue/<issue-number>-<short-description>`. Established `fix/`, `feature/`, `docs/` and `chore/` prefixes are also valid for appropriate work, with issue numbers where applicable. Do not introduce numbered `step/NNNN-*` branches for routine work. Change documents are the numbered design records, not a competing work queue. Before implementation create or update the applicable numbered change. Allocate the next runtime-local four-digit ID from docs/changes/README.md, coordinate with concurrent PRs, use NNNN-description.md and a matching '# Change NNNN — ...' title, and record related issues/PRs, scope, acceptance and evidence. Never derive the ID from a GitHub issue or upstream Forge step.
- Open a PR linked to the issue by number; group related fixes, retain existing CI history and close the issue when the agreed acceptance is met. Do not postpone integration of an independently qualified milestone merely because a different issue remains open.
- Maintain root CHANGELOG.md in the same PR as each notable consumer-facing change or reproducibility fix. Use Unreleased and Added/Changed/Fixed/Removed headings as applicable. Record actual behavior and compatibility changes, not CI polling or every internal commit. Move entries into a dated version section only during an explicitly authorized release; never invent a version, tag or release.
- Keep docs/plan.md as a forward roadmap and docs/handoff.md as a concise current agent handoff. Put historical evidence in docs/log.md or the numbered changes. Update docs/design.md when the architecture changes. Neither handoff nor plan is an append-only log. Keep dev/main and autonomous continuation rules.

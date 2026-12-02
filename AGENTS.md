# Development rules

- Read docs/plan.md, docs/handoff.md and the applicable change before implementation. main stable, dev active, short-lived step branches into dev by squash. No unqualified consumer pins or release.
- One portable runtime implementation, source inventory, stdlib compatibility patch set and diagnostics contract. Consumer-specific WIT, MCP, process, UI, permissions and transactions remain adapters. No patches to vendored Forge. Do not copy WASM deterministic entropy workarounds into native execution. Preserve the fixed-fixture-only WASM policy until explicitly approved.
- No silent lock upgrades. Bootstrap once, commit verified Cargo.lock, use --locked. No weakening the existing diagnostic contract to pass a gate.


- Follow the Forge/CAD library pattern: root ci.yml is durable configuration (branches, roots, actions, profiles, runner prerequisites, cache and evidence). Root build.yml only selects the desired profile. Do not select by PR title. Workflow dispatch may explicitly override selection. Default build.yml is fast; Linux first and qualify other platforms only at meaningful checkpoints.
- Keep .github/workflows/ci.yml and .github/actions/build/action.yml identical between Runtime and Remote. Generic workflow schedules Linux then optional secondary runners; action resolves/setup/cache/run/publish only. Project-specific implementation belongs under modules/ci/src/buildctl, not inline shell. Run python modules/ci/run.py --dry-run or --profile fast. Keep public functions first, private helpers below.

## Autonomous continuation

- Continue through as many approved steps as possible in each work session. Do not stop just to report progress or request approval already granted. Inspect CI, diagnose and repair failures, run risk-appropriate gates, update evidence and proceed when qualified.
- While external tests run, use independent approved work without cancelling or bypassing the required gate. Stop only for a genuine user decision, missing access/evidence that cannot be resolved, manual acceptance, or execution limits. Clearly report remaining blockers and never imply unattended continuation.
- Keep consumer-facing instructions and developer documentation current; preserve exact qualified consumer pins until a new runtime revision has independently passed the appropriate gate.

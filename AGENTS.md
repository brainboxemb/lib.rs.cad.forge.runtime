# Development rules

- Read docs/plan.md, docs/handoff.md and the applicable change before implementation. main stable, dev active, short-lived step branches into dev by squash. No unqualified consumer pins or release.
- One generic .github/workflows/ci.yml, no project-specific shell build scripts or profiles in workflow expressions. build.yml is the configuration contract; buildctl modules implement reusable planning, command execution and source preparation. Keep Python public functions first, private helpers below; type hints, clear docstrings, tests.
- Work Linux-first, fast default. Use profile selection at milestones, not cross-platform builds on every change. Batch related files into one commit. Keep CI logs and reports; no green claim for unrun or failed tests.
- One portable runtime implementation, source inventory, stdlib compatibility patch set and diagnostics contract. Consumer-specific WIT, MCP, process, UI, permissions and transactions remain adapters. No patches to vendored Forge. Do not copy WASM deterministic entropy workarounds into native execution. Preserve the fixed-fixture-only WASM policy until explicitly approved.
- No silent lock upgrades. Bootstrap once, commit verified Cargo.lock, use --locked. No weakening the existing diagnostic contract to pass a gate.

Use the same build contract as Forge CAD Remote: python -m buildctl --profile fast, --dry-run, --action, --pr-title; build.yml profile platforms and secondary_profile; unit/prepare-forge/runtime action names; build/report.json and build/logs. Keep generic controller code separated from source preparation. Do not fork another CI convention.

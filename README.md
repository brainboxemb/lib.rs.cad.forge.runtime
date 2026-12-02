# Forge Runtime

One shared RustPython/Forge runtime for the SolidCraft plugin and Forge CAD Remote. The portable interpreter, frozen Python modules, model compilation, execution, diagnostics and output contract belong here. WIT and MCP transports belong in consumers.

Step 0001 is an experimental extraction, not a released or integrated crate. The source inventory and exact portable stdlib patches originate from plugin PR #8, commit b55894c3d9ca418e5fcc63fd3bb4b019df6ba563. The Native runtime is qualified on Linux at commit 6f92d9a707adcdb7b1d636072eadffe4e82152fb and the experimental Remote adapter now uses that exact pin. WASM/plugin migration and production release remain separate. See [developer manual](docs/developer_manual.md), docs/plan.md and docs/handoff.md.

## Development

```sh
python -m pip install -r requirements-build.txt
python modules/ci/run.py --dry-run
python modules/ci/run.py --profile fast
python modules/ci/run.py --profile runtime
```

The generic CI workflow and composite build action are identical to Forge CAD Remote. Stable CI policy, actions, dependencies and profiles live in root ci.yml; root build.yml selects the requested profile. Python build support is in modules/ci/src/buildctl. PR titles do not select builds. Start on Linux; explicit qualification only for other platforms. No CAD installation needed for shared-runtime tests. The WASM adapter, entropy restrictions and real host qualification are later steps; no security sandbox is claimed for Native.

For the isolated source-location investigation (issue #2), use `python modules/ci/run.py --profile diagnostics` on Linux x86_64. This compares a checksum-pinned official upstream RustPython prerelease with CPython. It neither changes the locked embedded runtime nor replaces its strict test gate.

# Forge Runtime

One shared RustPython/Forge runtime for the SolidCraft plugin and Forge CAD Remote. The portable interpreter, frozen Python modules, model compilation, execution, diagnostics and output contract belong here. WIT and MCP transports belong in consumers.

Step 0001 is an experimental extraction, not a released or integrated crate. The source inventory and exact portable stdlib patches originate from plugin PR #8, commit b55894c3d9ca418e5fcc63fd3bb4b019df6ba563. The existing plugin and Remote remain unchanged until qualification. See docs/plan.md and docs/handoff.md.

## Development

```sh
python -m pip install -r requirements-build.txt
python -m buildctl --dry-run
python -m buildctl --profile fast
python -m buildctl --profile runtime
```

The generic CI workflow calls the same controller. CLI flags, action naming, platform selectors, profile names and build/log evidence layout follow Forge CAD Remote. Project-specific actions remain configured in build.yml. All project-specific actions, dependency order, runner selection and profile definitions are in build.yml. Start on Linux; explicit qualification only for other platforms. No CAD installation needed for shared-runtime tests. The WASM adapter, entropy restrictions and real host qualification are later steps; no security sandbox is claimed for Native.

For the isolated source-location investigation (issue #2), use `python -m buildctl --profile diagnostics` on Linux x86_64. This compares a checksum-pinned official upstream RustPython prerelease with CPython. It neither changes the locked embedded runtime nor replaces its strict test gate.

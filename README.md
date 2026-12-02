# Forge Runtime

One shared RustPython/Forge runtime for the SolidCraft plugin and Forge CAD Remote. The portable interpreter, frozen Python modules, model compilation, execution, diagnostics and output contract belong here. WIT and MCP transports belong in consumers.

Step 0001 is an experimental extraction, not a released or integrated crate. The source inventory and exact portable stdlib patches originate from plugin PR #8, commit b55894c3d9ca418e5fcc63fd3bb4b019df6ba563. The existing plugin and Remote remain unchanged until qualification. See docs/plan.md and docs/handoff.md.

## Development

```sh
python -m pip install -r requirements-build.txt
python -m buildctl plan
python -m buildctl run
python -m buildctl run --profile native
```

The generic CI workflow calls the same controller. All project-specific actions, dependency order, runner selection and profile definitions are in build.yml. Start on Linux; explicit qualification only for other platforms. No CAD installation needed for shared-runtime tests. The WASM adapter, entropy restrictions and real host qualification are later steps; no security sandbox is claimed for Native.

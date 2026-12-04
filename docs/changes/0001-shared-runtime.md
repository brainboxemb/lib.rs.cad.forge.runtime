# Change 0001 — shared portable runtime


Maintainer approved shared repository and generic CI configuration 2026-12-02. Use the plugin's pinned Forge and RustPython stdlib sources and exact portable patches, not the broader Remote host environment as baseline.

Expose a Rust compile/execute interface returning structured IR, diagnostic and bounded output, plus a host callback interface. Actual geometry remains the ordinary Forge EmbeddedConnector/Backend. Consumers own permissions, transaction handling, native thread/process lifetime and WASM host grants. Strict error locations must remain visible. WASM initially stays fixed-fixture only; the candidate native runner is for trusted source, not a sandbox.

Implement and qualify in ordered slices. build.yml alone selects profile, action dependencies and runner matrix; ci.yml only checks out, installs build dependencies, resolves plan, caches, executes controller and publishes evidence. Python implementation is separated into focused modules. No production migration until qualification.

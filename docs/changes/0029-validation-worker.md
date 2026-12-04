# Change 0029 — Packaged validation worker (#55, Remote #134)

Introduced in [commit d2d26fec](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/d2d26fec). Original file: `validation-worker.md`.

Depends on qualified reusable SourceValidator #58. Preserve its existing
guest ABI, locks and resource policy. Produce a separate private executable
with the exact zero-import guest bytes embedded at build time and the
runtime/Forge/guest identity in its startup handshake. The consumer can
keep the current product lock unchanged; no external Python, WASM path or
CAD connector is needed for validation. Build guest through the same helper
as the full qualification harness. No product integration or authority
change yet.

A serial bounded JSON-lines stdio contract accepts only request_id, mode
(syntax/model) and source. Syntax is compile-only; model first checks syntax
then evaluates in the isolated guest. Responses contain stage-specific
status and bounded diagnostics, not raw IR, logs or backend details. Empty,
oversize, malformed and partial requests fail closed; host limits are
unavailable rather than invalid source. Actual packaged worker qualification
checks identity, serial syntax/model results, Unicode source positions,
guessed API, no syntax side effects, resource denial and recovery, on Linux
and Windows. The package manifest records executable and guest hashes and
unchanged lock hashes. Consumer process supervision, package verification
and Editor/MCP wiring remain subsequent slices.

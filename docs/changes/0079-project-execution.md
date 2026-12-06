# Change 0079 — Project execution ABI candidate

Refs #125, #142 and validation candidate #170. Branch-only implementation for the requested Remote multi-file feature. No production ABI adoption or consumer repin until reviewed and qualified. Retain the single public ProjectSource owner in the host candidate.

Use negotiated ABI 2 plus the two project input exports, with identical callback signature and bounds. No new imports, filesystem access, permission, native fallback or source quotas. Same Runtime report/event/handler lifecycle for single and project input, fresh store, mutually exclusive input and configured transport. Public project call on ABI 1/2 fails before dispatch. Project hash/size/module metadata only. Source-only APIs and ABI 1/2 remain unchanged.

Qualify actual guest/host single and project execution, unchanged transport, missing module, helper replacement, old ABI rejection, wrong identities, missing config, one-use input and recovery. Synthetic callback/diagnostic qualification is not actual native CAD. Source snapshot resolution and Remote integration are separate. No release.

## Maintainer decision — 2026-12-06

Supersedes earlier compatibility proposal: ABI 3 is the only supported **product execution** ABI. Preserve authored Python scripts and the ordinary Rust Runtime::run API, not old host/guest combinations. Old release revisions remain reproducible. Reject ABI 1/2 manifests at the product loader, no fallback. Keep separate zero-import validation and internal qualification fixtures distinct from product execution; remove redundant product build/test paths when migrating all active consumers. Do not remove independent sandbox/transport negative coverage.

## Project preprocessing and sandbox module lookup

The host prepares a bounded immutable source snapshot before validation or execution. Inputs: active entry source, descriptor directory, ordered import paths, explicitly authorized local roots, and current editor buffers (where applicable). Expand relative path patterns according to pinned CBPF semantics. Discover imports using Python syntax analysis without executing source; recursively resolve the required modules, retaining package parents and first-match precedence. Handle cycles by module identity. Reject missing/ambiguous/unsupported imports with actionable diagnostics; never silently omit dynamic dependencies. No script concatenation, automatic remote/Assistant grants, scanning unrestricted host directories or host filesystem fallback in the guest. The sandbox's in-memory finder resolves Python imports from the supplied source records using logical filenames. Both validation and Run use the same snapshot. The preprocessor belongs in shared host-side project tooling, not the GUI and not the guest. Exact resolver support (including dynamic imports and package semantics) must be qualified against S110 before declaring it complete.

Historical exact head a08c0865d29a7a406b4c4bfbf3a235b9cca56ad3: run 47692538102 GREEN Linux and Windows (ABI 1/2/3 public fixture, 21 core + 2 numeric + 3 actual integration tests; all three catalog IR cases equal). This is evidence for the prior candidate, not the simplified contract or native CAD.

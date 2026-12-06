# Change 0078 — S110 multi-file project validation candidate

Refs Runtime #125, design #142, experiments #134/#135 and Remote #268/#269. Maintainer approved Remote project implementation; this is a branch-only port of the previously qualified validation contract to S110, pending formal API/ABI review. Do not merge or repin a consumer merely on this candidate.

## Scope

Reuse the exact bounded ProjectSource manifest and importer from experimental 92c3b395 (canonical JSON, <=64 modules, 64 KiB aggregate decoded UTF-8, 512 KiB wire). Add opt-in zero-import project validation guest; preserve the normal source-only guest and ABI 1/2 execution. A project guest uses the same VM/runner, no ambient filesystem, no new imports or permissions. Retain all single-source behavior and pinned source, dependency and toolchain identities.

S110 supports flat named imports with ordered directory/glob paths on trusted CPython. Consumer resolves the explicitly authorized modules and first-match precedence before constructing the manifest; manifest duplicates and reserved roots are still rejected. Test flat HubPanel-style modules, helper replacement and missing module, cbpf shadow rejection, multi-file syntax, package behavior and source-only compatibility. Do not modify frozen CBPF or claim helper runtime source-location parity. Execution ABI 3 and consumer integration remain separate.

## Qualification

Use existing normal CI/guest build infrastructure and separate explicit candidate profile, actual S110 guest/host. Retain prior raw malformed input checks; no general CAD or publication claim. No result yet.

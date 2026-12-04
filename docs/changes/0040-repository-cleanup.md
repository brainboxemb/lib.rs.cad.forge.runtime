# Change 0040 — Repository cleanup

Issue: [#83](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/83). Status: implementation and qualification pending.

## Motivation
Make the runtime an independent, understandable and testable library.

## Design
Separate handoff, plan, history, architecture and developer instructions. Number change records in dev integration order; preserve old IDs 0001–0010 and map previous paths. Use MIT for project-owned code, preserve upstream licenses. Keep the existing source, lock and guest pins and security boundary unchanged. Promote qualified dev to main via merge commit, not a production release.

## Acceptance
- Sequential unique IDs and matching titles/index; retain original evidence.
- Short handoff and forward roadmap; design and local tests discoverable from README.
- MIT metadata and upstream attribution audit; independent local examples and release automation follow as separately qualified slices.
- Fast tests and required promotion gates; no consumer repin or production execution grant.

## Verification
Pending CI and promotion. Upstream RustPython MIT notice recorded; complete third-party distribution audit, including explicit licensing of the frozen Forge DEV source, remains a release blocker. Remaining items tracked in #83.

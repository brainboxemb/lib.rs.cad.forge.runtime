# Change 0075 — Simplify ordinary CBPF dependency updates

Refs #162, #90, #95. Maintainer-approved qualification-chain audit 2026-12-06. Measured 72.8 runner-minutes across 11 Runtime runs for the S107/rename migration, including 41.5 minutes for the locator-only change.

## Scope

Extend the existing immutable snapshot inventory command. Resolve an accepted step tag to its full commit, verify the fetched Git objects, and explicitly apply the source/replay/license pin together in the clean working tree. Retain all previously selected fixture targets and independent expectations, reject modified recorded connector traces, do not automatically change package namespace or redistribution policy. No changes to Cargo, product source, ABI, or merge gates. Default command stays read-only.

Replace step-specific counts with exact case identities while retaining the original coverage. Follow-up risk-based gate selection and authenticated evidence reuse will be reviewed separately; do not bypass current required checks.

## Acceptance

Exact tag resolution; coherent metadata update, no-op at existing pin; reject dirty or changed expectations/traces. Retain all fixtures, run fast and actual snapshot inventory check, then targeted regression of changed verification harnesses. Measure ordinary update without hand-editing tests. No release.

Status: implementation in progress; qualification pending.

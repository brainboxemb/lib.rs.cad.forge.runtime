# Change 0076 — Read-only exact-tree promotion audit

Refs #90, #95, #162; coordinate with Remote #179. This candidate follows Change 0075. Do not integrate before 0075 or reuse its change number.

## Problem and measured evidence

Promotion #160 ran extended dev 47648955983 (469 s) and main PR 47648983514 (387 s), with 537 seconds of duplicate platform runner work. API Git objects prove the dev commit 4fddbb0a and tested merge commit 33c0d342 had exactly the same tree f3700e12. However, the PR started 17 seconds after the dev plan and completed 65 seconds before the dev aggregate: no successful dev evidence existed when the promotion was planned.

Prefer initiating promotion after successful dev qualification, rather than building a polling service or a new cache.

## Scope

Read-only diagnostic of an explicitly identified historical or current promotion, using authenticated GitHub API calls through the standard gh CLI. Check exact merge parents and Git tree, same-repository CI push on dev, workflow identity, all expected successful job identities, artifact metadata and completion ordering. Output the observed IDs and a candidate/non-candidate decision, never authorize a merge, bypass a check, change permissions, or relabel artifacts.

This is deliberately not a gate implementation. Existing workflow/action/controller policy trust, exact report contents and artifact integrity, approved external-input policy, current protected-ref checks and exact commit-dependent artifact generation must be addressed before any reuse can authorize a required check. No CI workflow edits or release changes in this candidate.

## Acceptance

Unit fixtures must reject wrong parents/tree, fork or PR runs, failed/missing jobs, missing/expired/duplicate evidence and a dev run that completed after promotion planning. Verify the actual historical example against the API, document any limitation. Current gates remain unchanged.

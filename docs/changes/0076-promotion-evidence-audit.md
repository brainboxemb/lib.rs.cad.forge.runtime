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

## Additional actual promotion evidence

Sample of successful CI pull-request runs from dev, paired by exact head SHA with successful CI dev pushes (4–6 December): 17 pairs, only 2 had completed dev evidence before the PR run started; 15 did not. This is a timing comparison, not a claim that every pair had an identical tree or equivalent policy. It explains why automatic reuse alone would have little benefit unless promotion sequencing also changes.

Two sequential cases were independently confirmed from checkout logs, authenticated Git object metadata, jobs and artifact metadata:

| Dev run | Main PR run | Identical tree | Dev evidence ready | Duplicate platform runner time |
| --- | --- | --- | --- | ---: |
| 47582253867 | 47632801496 | 48d9ab3285e2f7c2281cf22fa348aa3bf4696f72 | Yes | 576 s |
| 47351129617 | 47352416814 | e0942d9bf6df761d9bc782b0a24e498f93446f8a | Yes | 560 s |

Both had four successful dev jobs and two unexpired artifact metadata records with the same dev SHA. Combined duplicate platform time: 1136 s (18m56s). Report bytes and authorization policy have not been independently checked; these are possible savings, not already achieved or authorized.

The first audit PR run failed sequential document numbering because Change 0075 was not yet on dev. After #163 merged, the branch was reconciled and indexed; run 47655442235 passed 110 Python tests (including six new audit tests), then failed only Ruff formatting. The next candidate corrects that formatting. No change to existing gate behavior.

## Archive-level audit

The existing report archive is sufficient for a read-only integrity check: no new cache or artifact format. Optional `--verify-reports` downloads the exact two dev-run archives through authenticated GitHub API calls, checks their published SHA-256 digests, compares the resolved action sequence and passed statuses against committed ci.yml, checks exact source and Cargo.lock identities, and verifies the archived guest and worker hashes and revision. It never extracts or executes archived code and cannot authorize a merge. Missing or incompatible evidence is rejected.

A live repository permission review returned `protected: false` for both dev and main and no visible rulesets. The branch-protection administration endpoint returned 403. Therefore this diagnostic does not establish a trusted protected-ref chain; **do not activate reuse as a required-check substitute**. Gate policy and protection must be explicitly reviewed. Do not change repository permissions as part of this candidate.

Actual archived qualification proof, 2026-12-06: downloaded the current accepted DEV run [47655384429](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47655384429) artifacts 15990407145 / 15990148647. Both archive digests match the authenticated API; the lock Git blob matches committed 4f8cdf34aff2c6b7cce282f8e3dec5865f64daf4. The actual archive verifier (source Git blob 6754fd4c5b5ead7b6ad5f3f362d887d2445623da, before formatting-only adjustment) passed both platforms against the exact committed action graph and source identities, including 12 Linux and seven Windows actions and both guest/worker byte hashes. Local validation took 0.355 s / 0.284 s, excluding download. Historical dev 47351129617 artifacts 15849643528 / 15850755157 also passed the archive verifier with their own committed action graph (11 Linux / seven Windows), lock and source identity. The other historical pair's archives were downloaded and their digests/manifest hashes inspected, but the GitHub API currently returns 404 for commit eee9a842; do not authorize reuse of that evidence. No run has been skipped. Candidate run 47657589723 passed 116 Python tests then failed Ruff formatting only; fix formatting and add exact Git input-resolution tests before integration.

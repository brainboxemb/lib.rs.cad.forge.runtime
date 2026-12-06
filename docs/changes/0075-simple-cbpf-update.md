# Change 0075 — Simplify ordinary CBPF dependency updates

Refs #162, #90, #95. Maintainer-approved qualification-chain audit 2026-12-06. Measured 72.8 runner-minutes across 11 Runtime runs for the S107/rename migration, including 41.5 minutes for the locator-only change.

## Scope

Extend the existing immutable snapshot inventory command. Resolve an accepted step tag to its full commit, verify the fetched Git objects, and explicitly apply the source/replay/license pin together in the clean working tree. Retain all previously selected fixture targets and independent expectations, reject modified recorded connector traces, do not automatically change package namespace or redistribution policy. No changes to Cargo, product source, ABI, or merge gates. Default command stays read-only.

Replace step-specific counts with exact case identities while retaining the original coverage. Follow-up risk-based gate selection and authenticated evidence reuse will be reviewed separately; do not bypass current required checks.

## Acceptance

Exact tag resolution; coherent metadata update, no-op at existing pin; reject dirty or changed expectations/traces. Retain all fixtures, run fast and actual snapshot inventory check, then targeted regression of changed verification harnesses. Measure ordinary update without hand-editing tests. No release.

Status: implementation and combined/extended qualification passed; final fast candidate pending.

The first fast review found one formatter-only issue (47651594032); all 100 Python tests passed before Ruff. The next candidate removes snapshot-specific counts from native and WASM qualification, retains all 57 upstream, four local/derived and eight diagnostic identities in a single policy, and validates generated case names against the committed inventory. A resource-canary test still used 69 anonymous placeholder rows; adapt its inputs to the exact names while preserving every original assertion. Inventory checks now automatically compare all three metadata groups with the actual accepted snapshot instead of requiring a human to decode large log payloads. An explicit update remains a local diff, not a release.

Introduce one opt-in `cbpf-update` profile for ordinary same-namespace source updates, combining inventory, existing native parity, dynamic WASM source-input and recorded replay in one Linux runner. No changes to fast/default, dev or main automatic selection. This PR changes the fixed fixture harness as well, so final qualification will include the existing extended gate. Ruff format failures now include diffs, not just filenames; the check remains read-only and fail-closed.

Automatic selection is restricted to the normal fast PR lane: exact first-parent diff, regular modified source/replay/license metadata, optional admitted narrative text, and coherent same-namespace update verified by the update contract. The selected combined profile verifies the actual tag and objects. Mixed Rust/stdlib, changed traces, changed licenses or other metadata changes select extended instead; explicit profile overrides and current dev/main promotion checks are unchanged. Test actual Git trees rather than trust labels or filenames. Evidence reuse for promotions remains a separate change with shared Remote CI coordination.

## Qualification results — 2026-12-06

- Combined profile [47652952044](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47652952044) passed on Linux with both dependency caches restored. 352 s from run start to completion (288 s of controller actions by log timestamps). Native 110 s, WASM source-input 70 s, recorded replay 88 s. The profile was explicitly selected in build.yml for this test; actual automatic selection of a metadata-only upstream update remains unproven in GitHub CI, though the real Git-tree unit fixtures passed.
- Extended candidate [47654548130](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47654548130) passed Linux and Windows and required aggregate ci. Wall from plan start to ci completion 356 s; Linux 324 s, Windows 171 s. Native execution 50.40 s Linux / 39.10 s Windows; 26 tests on each platform. This qualifies the changed harness and reference identities with the existing promotion gate. Restore build.yml to fast before integration; no default or promotion gate change. The new snapshot must still be a real accepted tag, and changed independent expectations require explicit review.

# Change 0048 — Standard Rust repository and documentation governance

Issue [#95](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/issues/95). Maintainer approved 2026-12-04. See [Rust repository standard](../rust_standard.md).

## Scope
Set the architectural and release direction, leading documentation rules, and migration order before implementation. No experimental historical projects on main; regular library crates and tests. Preserve exact dependency/source pins and consumer compatibility. Do not introduce additional custom caching.

## Acceptance
Main AGENTS directs agents to dev or its named active track. Current plan/handoff/design evolve on dev; standard release by immutable Git tag, distribution still separately authorized. Number subsequent migration changes and retain measured qualification. This change itself does not move code, weaken a gate, publish or repin a consumer.

Implementation is in [PR #96](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/pull/96); standard and leading documentation rules are recorded before the layout change.

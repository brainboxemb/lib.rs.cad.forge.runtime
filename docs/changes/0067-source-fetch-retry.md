# Change 0067 — transient pinned-source transport retries

Remote validation-cross Windows job 144698381763 (run 47231161079) failed during prepare-forge with WinError 10054, before validation. A pinned raw-source GET currently has one attempt.

Use at most three attempts (0.5 s and 1 s backoff) for transient connection, timeout, incomplete-response, and selected HTTP errors only. Permanent HTTP failures and invalid source bytes fail immediately. Existing pinned URL, bounded read, byte count, Git blob digest, cache and staging semantics are unchanged. No source or runtime pin changes.

Qualification: deterministic controller tests for recovery, cache hit, exhaustion, permanent HTTP error, and integrity failure; fast gate, then normal development extended qualification. Consumer migration remains separate.

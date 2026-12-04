# Change 0031 — Opt-in staged length parameter callback (#64)

Introduced in [commit 64ce67e4](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/64ce67e4). Original file: `staged-parameter-callback.md`.

Follow merged core #65 (fast 47230276111, 51 controller and 11 core tests).
Integrate its typed length table into the existing BoxTransaction and
the existing StagePeer callback, not a second transaction or interpreter.
Default fixed/dynamic literal policy remains unchanged, with two calls.
Only an explicit experimental source-run mode permits up to sixteen
literal mm declarations followed by one centered typed Box and Measure.
Add callback ID 3 for parameters.add; existing 1/2 IDs, WASM import,
memory validation, deadlines, fuel, total bytes and fatal latch remain.
Confirmed declarations precede references; wrong replies and caught
denials are fatal. No derived expressions or raw command forwarding.

The experimental parameter mode cannot obtain a publication permit,
even after a successful guest and synthetic measurement. The real CAD
adapter must first qualify independent reopened parameter values and
associative recompute before designing publication. Existing literal
publication contract remains unchanged.

Retain all 18 WAT, nine fixed Python and five original dynamic source
cases. Add synthetic parametric source success, bad parameter reply,
unknown reference, default-mode denial and fresh recovery; record actual
guest and callback counts with no publication. Use the existing frozen
Forge Step0077 and shared Wasmtime host. No lock or consumer pin change.
Real native CAD geometry and associative parameter recompute are the
next separate Remote acceptance gate.

2026-12-03 — Exact combined WASM gate 47231066765 passed at bee1cfb1,
Linux job 144698062715, artifact 15787385626. All fixed WAT/Python and
original dynamic cases remained green; all five actual RustPython dynamic
parameter cases passed against the independent synthetic peer, including
wrong reply, unknown reference, default-mode denial and fresh recovery.
No parameter publication permit and no actual CAD. Restore the fast
profile and qualify the new core transaction unit test before merge.

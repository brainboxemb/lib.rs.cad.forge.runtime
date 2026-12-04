# Change 0033 — Literal top-down through holes (#71)

Introduced in [commit 1daf3e8f](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/1daf3e8f). Original file: `staged-top-holes.md`.

Verified frozen Forge Step0077 at b54cb6c0: explicit absolute-direction
Hole uses solid.hole(targets, position, direction, diameter), with
depth omitted for through-all. Countersink adds type=countersink,
cs_diameter and cs_angle. No face sketch or inferred direction query
is necessary for this explicit placement. Native hole replies must
preserve the target and provide a nonnegative feature identity.

Add one experimental top-hole mode to the existing shared BoxTransaction:
literal Box, 1–8 non-overlapping circular through holes or 90-degree
countersinks, exact top-plane entry, -Z direction, entire outer circle
inside the Box, countersink depth strictly below thickness. No raw
expressions, other target, arbitrary axis, blind depth, threads, feature
patterns, other solids, or mixing with parameter mode yet. Compute
expected volume from cylinders and frusta; bounding box unchanged.
Normalize actual hole replies with unique feature identity. Fatal failure,
limits, guest result and independent observation remain host-owned.
No publication permit in this experimental mode.

Use the existing checked host and one additional callback ID for
solid.hole. Retain all fixed and dynamic cases and the existing length
mode. Add actual Forge Python source producing four countersinks,
simple hole, edge and overlap denial, default-mode denial and recovery.
Synthetic peer must calculate geometry separately; real CAD/reopen
topology is the next consumer milestone. No new interpreter, dependency,
lock or consumer pin.

2026-12-04 — Combined shared WASM gate 47288895188 passed at 1ab8e4f2,
Linux job 144892276042, evidence 15819136164. All 18 WAT, nine fixed
Python, five original dynamic source, five parameter source and six
top-hole source cases passed. Actual frozen Forge source for four
countersinks produced six callbacks and synthetic independently
calculated volume; edge/overlap/default mode failed closed and fresh
recovery passed. No actual SolidCraft or publication claim. Restore
fast profile and qualify the new core geometry/sequence/quota tests.

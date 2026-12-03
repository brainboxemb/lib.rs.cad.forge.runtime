# Upgrade shared Forge runtime to accepted Step0077 (#54)

Maintainer requested Step0075 or newer. Exact accepted Step0077 source
b54cb6c0c267fe2c4a6695e985156bc78d1f9f34 and build evidence
0e6dbaaf12150706650bcea272887331b4a07611 are verified upstream (1559 tests,
all gates passed). First explicit inventory maintenance action generates a
candidate Forge section from the exact Git tree and independently checks
checkout bytes against blob identities and accepted upstream manifest.
Preserve all 75 prior fixture targets; add eight pairs for contour mirror,
solid mirror, presentation/material, shell, text and three tube families.
The old 41 reference cases and all diagnostics/capability/callback tests
must remain; expected reference count becomes 49 (46 source models plus
three explicit derived Enum cases). Review source/module additions and
removals and any intentional IR contract changes before committing the new
inventory. No change to stdlib, lockfiles, runtime source pin or consumer
pins in this first action. Candidate artifact is not qualification.

Next: commit reviewed exact inventory, adapt fixture inventory counts
without weakening assertions, run independent upstream expected-IR / CPython
checks, native RustPython and zero-import dynamic WASM, then fixed/dynamic
callback and resource regressions. Keep unsupported symbolic/CAD capability
separate. No production authorization. Forge DEV #339/#340 owns modeling
skill and public API artifacts; reuse existing accepted modeling.json and
api.json with the same source identity, do not introduce a second API
registry.

Initial run 47190758969: all 43 controller tests passed; candidate generation failed because legacy bolted_flange and component_enum fixtures reside under tests/fixtures, not examples. Verified the three exact upstream Step0077 blobs are identical to the prior manifest. Preserve each prior row's original source location, changing only the step prefix; new examples use examples/. Add a mapping regression. No fixture removed.

Inventory gate 47191800650, job 144559018883, artifact 15765909620 passed 44 controller tests. Recovered exact generated Forge section: 167 modules (nine added, none removed); 91 fixture files (all 75 old blobs and lengths unchanged, 16 new). Commit the reviewed candidate with unchanged stdlib section and unchanged locks; select native cross-platform preview first. Adjust exact reference counts from 41 to 49 and derived WASM baseline counts from 49 to 57 without altering expected diagnostics or resource policy. No consumer pin or production authority change.

Initial pin run 47193600969 failed in controller tests before runtime: test_config still asserted the S63 inventory, and two synthetic Wasmtime baseline fixtures still had 49/50 rows instead of 57/58. Update their exact counts and source identity, preserving all negative tests and capability limits. Retry preview.

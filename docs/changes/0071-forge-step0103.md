# Change 0071 — Freeze qualified Forge DEV Step0103

Refs #143, review PR #145 and brainboxemb/tool.cad.forge.remote#210. Maintainer request 2026-12-05: update the shared runtime and deliver a current Remote developer preview.

## Source and contract

Move from Step0085 to immutable `snapshot/step0103`, commit `4b14c5f7ca50a64c79bac759205d8f6207c45551` (accepted source `34a58bbcce5ed5d637b11b762a2b4fa6c47a0db2`, archived qualification evidence `ee339a591036b7c362d5398d4b22ba6fffb00e6b`). No moving dev reference. Keep the existing stdlib, RustPython, Wasmtime and Cargo.lock identities; no Forge source patches or CAD-specific runtime policy. Keep ABI 1/2, existing permissions and resource limits.

Review-only [47573902375](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47573902375) on exact head `014ae46ff5647c3eb8905e981ab7ead19103ae0a` passed 93 infrastructure tests and existing inventory generator, verified tag and checkout bytes against Git blobs. Candidate: 205 Python modules (175 before, 30 added, 69 changed, none removed); all 97 prior fixture records are identical. Artifact 15954857861. The review did not execute Forge or change the live pin.

## Qualification

1. Preserve all 53 CPython reference cases and all native/WASM parity, diagnostics, recovery and permission regressions. Use independent upstream expected IR and explicit intent checks; any changed IR must be diagnosed and reviewed, not silently regenerated.
2. Run retained extended and exact public host/guest ABI 1/2 large-payload gates on Linux and Windows. Add a bounded selection of new upstream model/IR pairs for S87–S103 features after old parity is established; do not remove old cases.
3. Record exact candidate evidence, restore default fast profile, integrate to dev, qualify permanent main and exact consumer guest/host pairing. Remote owns its actual CAD/model/parameter acceptance, consistent reference/worker pins and package.
4. Multi-file project execution ABI 3 remains a separate design/qualification track (#125/#142). Unknown Forge DEV distribution license remains a public release blocker (#83); do not imply release or expanded execution authorization.

## Status

Source, extended runtime and transport qualification passed; permanent-lane promotion and Remote CAD/package acceptance remain. Historical failed runs are recorded below.

First extended run [47574113829](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47574113829) stopped at validation: the exact pin assertions and source-bound UNKNOWN license record still named S85. Update those exact expectations to the verified S103 revision/module count; retain all license restrictions, fixture count, stdlib/patch assertions and all existing tests. No interpreter result yet.

## Additional source coverage candidate

After the retained S85 parity gate, add eight independent upstream source/expected-IR pairs from the exact S103 tree: `parameter_path_radius`, `component_constructor_model`, `assembly_decorator`, `assembly_alignment`, `occurrence_placement`, `configured_component`, `component_presentation`, `tapered_box`. Each of the 16 records has an exact Git tree blob/byte count; the existing materializer must verify the fetched bytes during CI. Retain all 97 prior records. Exact gates expand 49→57 source models, 53→61 CPython/native/WASM reference models and 61→69 fixed guest cases (70 with capability canary). No old assertions removed and no expected IR regenerated. This candidate is not yet qualified. Native Boss/plastic features and real CAD publication remain separate consumer geometry gates.

Retained extended gate [47574288993](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47574288993) on `a4b571d6078468d7cb139382e7f38e5bad350497` passed Linux and Windows, 93 infrastructure tests and 26 native runtime tests per platform including all 53 independent CPython/embedded model references. Linux fixed/resource/source/staged WASM and validation-worker gates passed; Windows native and validation worker passed. No prior fixture or expected IR changed. This establishes the S103 retained baseline; qualify the additional fixture group next.

## Replay and large-payload qualification

The optional execution-replay profile enforces exact source identity. The S103 Git tree contains all eight existing source files and eight connector trace files with identical Git blob IDs and byte counts to S85. Update only the replay inventory commit, retain all 34 original call comparisons and intentional final denial. Requalify actual independent consumer replay and ABI 1/2 large-payload on Linux/Windows; no regenerated traces or expanded authorization.

Expanded gate 47575120647 stopped in infrastructure validation: the resource-canary test still constructed a synthetic 61-case baseline. Update exact fixture count to 69 and capability count to 70; all prior resource limits, denial and recovery checks remain. No interpreter result on this failed head.

Run 47575561951: Windows extended passed; Linux 61 native model references and all 69 fixed WASM cases plus capability and resource checks passed. Dynamic WASM source-input gate stopped at its stale 61-total input count before model execution; synchronize it to 69 (61 model references plus 8 retained diagnostics/output/capability inputs). Keep ten syntax-only cases and all resource bounds unchanged. No completed extended Linux claim yet.

## Accepted candidate evidence

Exact head `df9d49d43d1ad46e172d27ab86ff74fdb176b360`: [47576173472](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47576173472) passed all selected Linux and Windows jobs. 93 infrastructure tests and 26 interpreter runtime tests each; 61 independent model references each; Linux 69 fixed and 69 dynamic WASM source cases, resource/capability, staged and worker gates passed. Combined transport and execution replay [47575330660](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47575330660) passed both platforms at review head `5f93a0c7d85c0e4c5f0bdde407f08cc692efbe2f` (review #147 closed unmerged; only subsequent fixture-cardinality checks differ). Restore default fast, integrate and promote without adding more functionality. Remote #254 owns real CAD and package checks. No distribution or new execution authorization.

## Permanent promotion and exact consumer handoff

Final fast 47577101159 passed; #146 squash-integrated dev `1125ffdcd1390c3636ba57cdc3717e4fd597f6e7` with identical qualified tree `d65a4ccedd7a7b940de3ed132edc37ccc218d5e8`. Integrated dev 47577359215 and promotion 47577380396 passed both OS; #148 merged main `4c6e87f0c5e512d3ff75af10884eb8149f63205d`, exact same tree with the integration commit as direct parent. To remove an unnecessary serial wait, independent host/guest pairing was run concurrently on that exact integration commit and retained as the intended immutable consumer pin after promotion. Exact ABI 1 and ABI 2 guest/consumer and large payload run [47577759040](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/actions/runs/47577759040) passed Linux and Windows. No gate removed; exact qualified revision is permanently reachable on main. Runtime source/transport integration complete. Remote #254 actual consumer acceptance still in progress at handoff.

# Historical development log

Snapshot before change 0040, from dev 049efb2a018546155147e740ae599a8c75fcb3d3. Original history remains at that immutable commit. Identical paragraphs across documents are retained once. Historical statements describe the state at their original date, not current guidance.

## Archived docs/handoff.md

# Handoff

Initial repository created by maintainer 2026-12-02. Architecture approved: one runtime, two host adapters. Starting point is plugin PR #8 commit b55894c3d9ca418e5fcc63fd3bb4b019df6ba563 (Forge Step0040); Remote PR #1 commit 6d0873c has successful VM imports, model IR and print/parameter tests, but fails strict source-location checks (12/13 Rust tests, run 46894808115). The plugin's comparable gate is 38/39 per OS. Do not claim either fully qualified.

Step0001A/B candidate: generic workflow delegates to buildctl, exact pinned portable inventory and patches, native-only first runtime candidate built on the plugin's minimal VM/stdlib features, shared Python modules and scoped host callback. Do not expose arbitrary Python through the WASM plugin. Native stack, OS policies and WASM entropy/linker adaptations require explicit adapter qualification. Consumer repos untouched. First fast gate verifies controller, manifests, source preparation and protocol types; no CAD dependency. Initial lock is deliberately not yet committed; generate and commit from a verified dependency resolution before normal runtime qualification.

First fast run 46897411687 succeeded: 5 Python controller/source-policy tests + 1 Rust core unit; action total 3.140s excluding runner setup. Secondary job skipped. Artifact 15615035249 contains exact Cargo.lock, SHA-256 1d81a7fe5b5eeec078f54ce4b422763c8932f2d276ff59c54395125884136003 (Git blob 01d9ab64272e4cff1b371306cedd52baedad09bf), independently verified after download. The next batch moves Cargo pin policy and cache fingerprint inputs into build.yml and a focused lock module; temporary bootstrap export enables committing exact lock bytes. No native interpreter test has run yet.

Second fast run 46897816003: 7 Python tests + 1 Rust core unit passed. Lock exported by this run has the identical Git blob (01d9ab64272e4cff1b371306cedd52baedad09bf) as the independently downloaded first artifact. Commit that exact lock and disable bootstrap. First interpreter gate remains a candidate; keep it separate from consumer integration.

Final locked fast gate 46898046631 passed (7 Python tests, 1 Rust unit). Maintainer clarified that the library should follow the Remote application conventions. Align the library's CLI, profiles, platform selectors, action names, evidence layout and CI jobs with Remote. Retain the declarative command/handler graph and thin workflow, not a second application-specific CI implementation. Remote repo itself is untouched in this batch; a byte-identical shared workflow is a later consolidation. Revalidate fast before selecting runtime.

Aligned build contract validated: 46899015720, 004f419f, 7 Python + 1 Rust core tests green, qualify skipped. Two intermediate configuration migrations failed because not all profile keys had been renamed; corrected before runtime. Next Linux-only runtime profile runs exact 80 selected stdlib and 103 Forge blobs, portable imports, host callback/denial and scope cleanup with a deterministic test peer, IR/log/parameter checks and unchanged strict diagnostic cases. No SolidCraft host or desktop is needed. The peer validates transport-neutral callbacks, not actual geometry.

First common runtime gate 46899252687 (08de1db0): verified 80 stdlib + 103 Forge blobs; portable RustPython compiled with the minimal selected library; real imports, source-to-IR, parameter binding, print capture and callback scope tests passed. 3/4 Rust tests passed; the strict diagnostic case reproduces the same syntax filename and invalid-dimension line defects as Remote (and the plugin). No platform matrix or SolidCraft process started. Add typed HostError permission denial to preserve the plugin's BACKEND_PERMISSION_DENIED contract, actual Forge execution against a scripted host (including independent expected calls and failure), and raw VM diagnostic observations. No changes to Forge sources or relaxed diagnostics.

Run 46900030316: the successful scripted Forge Box path reached the expected body and measurement assertions; denial handling exposed a RustPython 0.5 debug assertion inherited from the plugin's PermissionError constructor. The correct VM API is new_os_subtype_error(...).upcast(), not new_exception_msg. Fix it centrally; rerun the real Python denial cases rather than weakening them. Raw diagnostic evidence confirmed AST nodes retain line 2 before compile, but VM traceback reports line 1; ast.parse itself yields <unknown>, line 3. Track in issue #2. The strict gate remains red until corrected; neither consumer was modified.

Linux runtime gate 46900353902 (e8df20df) confirms permission handling and actual Forge execution through the scripted host now pass; 4/5 Rust tests pass, only strict diagnostics remains red (two of five source-location cases). Upstream RustPython has substantial fixes after 0.5.0: #8580 (2026-08-23, filename in PyCF_ONLY_AST errors), #8983 (2026-10-07, syntax ranges), #9138 (2026-10-16, explicit AST positions). Before deciding whether to update or backport, add an isolated diagnostics profile using the official Linux pre-release binary 2026-11-30-main-110, pinned commit ce89eaa6b02fac64a5e3881d5a3aaaa19f0cffac and verified binary/stdlib SHA-256. Compare five raw location cases against CPython. This profile is an experiment only: no change to the locked embedded runtime, no WASM or consumer qualification. Existing runtime gate remains strict. The new action uses build.yml and a focused Python module, without project-specific workflow logic.

2026-12-02 — CI structure correction: maintainer requested the existing Forge/CAD library pattern rather than treating Remote's old workflow as the reference. Root ci.yml now holds stable policy, root build.yml selects the profile, identical GitHub workflow/composite action in both Rust repos, Python support under modules/ci/src/buildctl and local launcher modules/ci/run.py. No PR-title selection. Reset selection to fast for a clean Linux verification; do not treat this infrastructure gate as runtime acceptance. Previous diagnostics experiment 46901574559 passed all five CPython comparison cases with the official Nov 30 RustPython prerelease, zero mismatches; embedded 0.5.0 strict gate remains red. No interpreter upgrade, WASM or consumer qualification in this batch.

Aligned CI fast gate passed: 46903083617 (10 Python tests, 1 Rust core unit). Only Linux ran; secondary qualification skipped. The workflow, composite action, launcher, configuration reader and runner setup module have identical Git blobs across both repos. Separate the configured default from the active build selection so validation never assumes that every branch selects fast. Select diagnostics in build.yml for a real non-fast workflow verification; this must not compile RustPython or start other platforms.

Both final CI alignment runs passed: Remote 46903350905 (7 Python + 9 Rust + 2 stub), Runtime 46903398298 (10 Python + 5 diagnostic comparison cases, zero mismatches). The latter selected diagnostics from root build.yml and did not install Rust. No secondary platform ran.

Candidate interpreter upgrade: use published RustPython 0.6.0 (tag commit b2626c56dedfbd7d6f516e53f2fc392a514a0b31, 2026-10-02) before considering the Nov 30 prerelease (0.6.1 development, requiring Rust 1.100). Source inspection confirms 0.6.0 already supplies the original filename and reconstructs source positions from AST. It predates further upstream October fixes; no assumption that all diagnostics pass. Use its own verified stdlib inventory, 79 selected files instead of 80 (upstream removed collections/_defaultdict.py), retain 103 unchanged Forge files. Rebase the three exact contextlib/inspect/tokenize patches (all anchors verified); remove io patch because upstream now handles absent FileIO. Direct BigInt 0.12.0 matches the published VM; explicitly refresh lock in Linux-only dependency-refresh profile. Old locked 0.5.0 preserved at 2d603c969dc4e9539d819c6fc6fc5521da3d039e. No consumer migration or release. After lock recovery, disable bootstrap and run the existing strict runtime gate, plus the raw AST parity fixture. If 0.6.0 still fails, compare actual evidence before selecting a later interpreter or narrow backport.

Dependency-refresh 46904772849 succeeded on Linux: 10 Python tests, Cargo resolved 281 compatible packages, BigInt 0.12.0 alignment verified. Exact lock recovered from build log (Git blob 1677e4c23092209a9ee6a8de65329282a1820c62, 69,331 bytes from base64 length). Commit it, disable bootstrap and remove temporary export/profile. Next build.yml selects runtime; test actual 0.6.0 embedded VM, shared Forge contract and five-case raw AST comparison. No cross-platform, GUI or host download.

Prepared the independent full Forge IR reference gate on step/0001-ir-parity without cancelling the active 0.6.0 runtime run. The existing pinned 22 fixture files (11 model/expected pairs) are verified by Git blob and length, compiled by independent CPython file and memory paths against the original Forge source, and then compared to the exact shared embedded runtime IR. Separate references action and focused Python module; fast profile does not download the fixtures. No geometry or WASM claim. Merge this candidate into the active step only after inspecting the current interpreter build.

0.6.0 embedded run 46905017695: locked core and source preparation passed; interpreter did not compile. rustpython-codegen expects ExprCompare.left/comparators and earlier FStringValue API, but the Cargo semver range selected Ruff 0.16.10. Verified the upstream 0.6.0 Cargo.lock pins all five Ruff packages at 0.16.5 and crates.io index has the non-yanked exact releases. Pin the complete five-package family at 0.16.5 in both Cargo.toml and ci.yml (also protects consumer dependency resolution). Retain prepared 11-model IR reference gate. Refresh lock explicitly, then retry runtime. No change to source-location expectations or consumer repositories.

Ruff correction dependency gate 46905628074 passed. Ten Python tests passed and Cargo resolved the exact five Ruff 0.16.5 packages and BigInt 0.12.0. Commit recovered lock blob 9ae9ad898f06d7221989817d2d49882f7a800b9d; disable bootstrap and remove temporary export. Resume full Linux runtime gate, now including independent CPython references for all eleven original Forge models and raw AST comparison. The earlier failed compile remains recorded and no existing acceptance has been weakened.

Run 46905834334: all 10 Python tests, core unit, verified source preparation and all 11 independent CPython file/memory/expected IR references passed. RustPython 0.6.0 VM/stdlib and Ruff dependencies compiled successfully. The library then failed a single type-inference error at vm.compile because 0.6.0 accepts impl Into<String> instead of String; remove redundant .into() and unused AsObject import. No dependency or gate change. Retry with same lock and cached runtime dependencies. Embedded IR parity and source diagnostics have not run yet.

0.6.0 runtime run 46906350934 (959b7ba9): all eleven embedded IRs matched independent CPython references, actual host execution/denial and import/output/parameter tests passed. 5/7 Rust tests passed. Strict Forge diagnostics improved from 3/5 to 4/5: only unclosed-bracket syntax location remains incorrect (line 3 rather than line 2); invalid dimension location now correct. Raw AST parity fixture failed because standalone print wrote to an absent stdout in the minimal VM, so gate fixture printing on __main__, without changing expected locations.

No stable 0.6.1 package exists in crates.io index. Select the smallest immutable upstream revision containing the actual syntax-range fix #8983, a40334179123949fbeef1cdc7557539c06cd187b (2026-10-07), version 0.6.1-dev, MSRV 1.99.0. Unlike the November prerelease this needs no Rust upgrade. Its exact upstream lock uses Ruff 0.16.10 and BigInt 0.12.0. All 79 selected stdlib blobs are byte-identical to 0.6.0 and three patches still match. No Forge changes. Explicitly refresh and lock the Git dependency graph. This is a development candidate, not a released interpreter. Preserve strict tests; prioritize native Remote preview after Linux runtime/geometry/desktop, then Windows preview; WASM/plugin qualification remains required for shared production release but not a prerequisite to the user's first native preview.

Dependency refresh 46907979566 passed: 10 Python tests, Cargo resolved 281 packages, exact upstream Git VM/stdlib plus Ruff 0.16.10 and BigInt 0.12.0. Commit recovered Cargo.lock blob 11be3253cb0b8677db2692abb17309bdb0e16dd1; disable bootstrap and remove temporary export. Strict runtime tests now run against the exact upstream revision. The Remote adapter migration has been prepared separately in step/0001-shared-runtime (fa1af282); do not use its placeholder pin until this gate passes.

**Native runtime GREEN:** run 46908688816 at 6f92d9a707adcdb7b1d636072eadffe4e82152fb. Ten Python tests, core unit and all seven embedded Rust tests passed. All eleven pinned Forge IRs match independent CPython references, all five raw AST location comparisons match CPython, and all five original strict Forge diagnostics pass. Import, output, parameter, host callback/denial and actual Forge execution against the scripted host passed. No CAD host or WASM used. The exact upstream #8983 commit a4033417 (0.6.1 development revision, Rust 1.99.1) fixes the remaining unclosed syntax error without a custom patch. Use this exact qualified library commit for the Remote development preview; no published release or plugin migration yet. Return routine build.yml to fast; do not repeat expensive runtime gate for documentation alone.

2026-12-02 — Native Remote consumer full Linux qualification passed at Remote commit f519ae5f, run 46918635316, using the unchanged qualified runtime pin 6f92d9a707adcdb7b1d636072eadffe4e82152fb. Independent real SolidCraft measurement, original-tab preservation, invalid-source revision check and GUI screenshots passed. Windows platform qualification is running in that Remote workflow. This is native consumer evidence, not standalone WASM/plugin qualification or a library release. Keep the existing consumer pin until a new qualified runtime revision is explicitly needed.

2026-12-02 — Windows Remote job 143595088286 in run 46918635316 failed only at compiling RustPython host_env (wmi.rs imports feature-disabled ctypes). Upstream #9000 fixes exactly this at a38bf3b54f78e3346f5a64e8b1201caeea4cc14b, five commits after the parser fix. See docs/changes/0005-windows-host-env.md. New pin candidate preserves all source blobs and registry dependency versions; qualify common runtime on Linux then Windows before updating Remote. No ctypes/host capability expansion.

2026-12-02 — Shared candidate be6f6c7 Linux green in 46920300543 (7/7 Rust tests, 11/11 CPython references, strict diagnostics; artifact 15627241781). Independently compared old/new evidence ZIPs: only git identity changed in the 279-package lock, all 185 frozen .py file hashes, patch evidence and 11 IR references identical. Upstream run 37637763008 also passed its explicit Windows host_env-without-ctypes check. Windows job 143600814771 now compiled the actual runtime successfully with --locked; all 10 controller tests and 11 CPython references passed, raw AST and contract passed, but five embedded tests failed at import encodings: missing encodings._win_cp_codecs, required unconditionally on sys.platform == 'win32'. Add three exact upstream Windows codec modules (mandatory helper plus mbcs/oem wrappers for native Windows codec APIs) to the shared, OS-independent frozen inventory; retain every existing blob and compatibility patch. Add actual Windows cp1252 and mbcs/oem ASCII round-trip assertions to the existing imports test. No new Rust dependency or capability change. Retry Linux then Windows. Remote pin remains on old qualified revision until the exact corrected runtime passes both.

2026-12-02 — Native Windows repair and codecs fully qualified at 9ae31c56bcc7a5ff561f39621c04bdc9aa6b1840 in run 46921703050, Linux job 143604689208 and Windows job 143605491313. Both passed 10 controller tests, 7/7 Rust tests including 11/11 CPython reference models, five raw AST cases and five strict Forge diagnostics. Windows codec round-trip assertions passed as part of portable_imports_and_host_scope. Evidence artifacts 15627802229 (Linux) and 15627407821 (Windows). Remote now pins this exact commit for full Linux + Windows portable preview qualification. Reset routine library build selection to fast; no runtime source or dependency change in this evidence update. WASM/plugin and production release remain separate.

2026-12-02 — Maintainer corrected integration cadence: use meaningful independently qualified PRs and promote stable milestones regularly, not a single draft spanning the roadmap. Native foundation PR #1 squash merged into dev at d1804587821ca1c8f99009304dd0ba388f6b7b78; tree byte-identical to final qualified documentation head 4b868de8. Promotion PR #3 targets main separately. Current Remote run retains the exact 9ae31c5 runtime pin. Preserve its reachability until a deliberate permanent-lane pin migration. Next features (WASM/plugin and release) are separate milestones; main Native scope does not imply their qualification.

2026-12-02 — Native foundation now in main f616d408 and dev d180458; promotion fast gate 46924162715 passed. Governance PR #4 is merged. Start an independent cross-platform checkout-byte reproducibility milestone from current dev (Change 0006) while Remote qualifies its staging-path repair. Existing Remote pin remains 9ae31c5. No new dependency or runtime semantics change; compare exact evidence on both OSes before integrating.

2026-12-02 — Checkout reproducibility run 46926392899 passed Linux and Windows. Independently downloaded both evidence archives (15630538865 / 15632385528), checked ZIP CRC and compared parsed sources.json and ir-references.json: identical across OSes, including all frozen file hashes and reference cases. Exact Cargo.lock SHA-256 also identical (1632a5d9b090ee8964286ef1a2e658621853f0109cc3e2fd094d5b036fe57400). JSON container bytes may differ by serialization line endings; their parsed content is identical. Maintainer requests issue-first normal branches and root changelog. Linked existing qualified PR #5 to issue #6, preserving its already successful evidence instead of replacing it. Added CHANGELOG.md and updated AGENTS.md; new work uses issue-number branches. Return routine build selection to fast; no runtime source or dependency change. Remote pin remains unchanged.

2026-12-02 — Step0050 migration (#13): upstream PR #222 qualification 46965380798 succeeded at 41c7c59d4f12d28af8d0248572a056158b811223 and squash merged as b7524f72399ae7d02f68bcdf35bc7f2909fa038d. Verified identical src, examples and pyproject tree identities between candidate and merged revision. Inventory pins all 126 Python files and 21 fixture pairs (all 11 prior regression names plus 10 new representative models); stdlib/patches/lock unchanged. Linux and Windows runtime gates required; no consumer pin before both pass. Package identity forge-dev-step0050 0.1.0 is not a unique version without step and SHA.

Step0050 initial Linux/Windows runs 46972369894 / 46972371821: all 21 independent CPython references passed on both platforms. Embedded runtime fails import of fnmatch because upstream fnmatch eagerly imports os/posixpath; Forge uses only fnmatchcase for names. Defer those imports to the three OS-dependent functions via the existing verified stdlib patch mechanism. No Forge patch, native host capability expansion, interpreter upgrade or relaxed diagnostic assertions. Rerun both platforms.

2026-12-02 — Step0052 upgrade (#16): upstream full run 46978289179 success at 16b88fe6871864b7b30f18bf5593f3d8835a4ced; merged dev 969fad0ca5f11cc829a127287d462d1941abb0d4 has identical src/examples/pyproject trees. Pin all 126 Python files; preserve 21 prior reference cases and add seven native Hole, consumer plate, fillet and deferred face cases (28 pairs). Keep stdlib patches, RustPython and lock unchanged. Independent Linux/Windows qualification required before consumer migration.

2026-12-03 — Step0056 candidate (#20), exact upstream a19f64cadac20eaa687d1d0094aa9c4fb2308638. All 28 earlier fixtures retained; four additional committed expected-IR pairs. No stdlib, dependency or lock changes. Select preview; check both platform runtime gates and do not infer native CAD acceptance from IR parity.

2026-12-03 — Step0056 #21 exact tested head cb28fb3e merged tree-identical at 28d0d5b78420bfc31dd6319f6dfb4d4b76e65d62. Linux job 144075431071 and Windows job 144077363327 passed; artifacts 15695276471 and 15693529352. Sandbox design review updated for current baseline, preserve native interpreter and lock, return routine selection to fast.

2026-12-03 — #22 locked fixed-source WASM probe PASSED Linux run 47061192143, job 144096826793, exact head 96c2878d6d8ee3b6ec5921a0fe150e8b27957208. Independently verified artifact 15696674073: ZIP CRC, wasm SHA-256 d14b791ed1b761c9ab0807306b1e4f318de04d4c16b484b506b7b8ff82814d41 (47,687,482 bytes), probe lock SHA-256 22aff00872d882fe375439808f5adfd2a342b46c76c54d0fb9613c63ceee0bf4. Node 24.22.3: zero imports; only memory and forge_fixed_bootstrap exports; two fresh randomly seeded instances passed, memory 23,789,568 bytes each, call times 1370.6/156.2 ms. Separate manifest/lock (222 packages) and native lock unchanged. No Forge/stdlib parity, production Wasmtime, untrusted execution or resource-negative qualification. Restore fast selection; next independent experiment should add frozen sources and stdlib in a new branch.

2026-12-03 — #24 fixed Forge WASM IR parity PASSED 47064276048, job 144107136777, exact head 9cbfead716249cb5c0dbb1681842b7cfb8c99da9. 26 controller tests and all 32 independently verified CPython IR fixtures match in fresh single-use guest instances. Downloaded evidence 15698549151: ZIP CRC clean, zero imports, four exact exports (memory and three fixture functions), 118 raw exports before restriction, wasm 65,540,408 bytes SHA-256 6d2202804124f6ad05a00e1fab2552863926eb39016d951a6a31b0c141dec2f0; raw hash 09149521f2d46b9687b37f6e35c3976afe7dcd3b69792ae1b7a461886c641853; isolated lock bffb06fad56d023f3909085d6a6288f3d92af1f7e7976d8ab1b55a441a612934; maximum observed linear memory 41,484,288 bytes, total fixture call time 62.17s. No native lock/pin changes. Restore fast selection; next fixed diagnostic/Unicode/resource-negative fixtures, then production engine qualification. No arbitrary source, CAD or production sandbox authorization.

2026-12-03 — #26 fixed WASM diagnostic/Unicode gate PASSED 47066330704 job 144114154140, exact code head 6c07267f1ac4f812fc75db03bf377d9b7c8d151f. Independently verified evidence 15699529651: ZIP CRC clean, all 40/40 cases passed (32 IR, 5 strict diagnostics, raw CPython AST source positions, Unicode, bounded output). Zero imports, exact four exports. SHA-256 db37105a7694e4ddf60a4d3979a6a2baee54289281a15fe03731fc7abba88e7b (65,548,615 bytes), reference SHA c87784f48e5fc6509c9be6dedfae9cbe5812bd7da10e0d92d5a0e870ee9b2e4c, lock unchanged bffb06fad56d023f3909085d6a6288f3d92af1f7e7976d8ab1b55a441a612934. Max observed linear memory 41,549,824 bytes, total calls 36.33s in Node 24.22.3. No arbitrary source, real CAD, Wasmtime or production sandbox qualification. Restore fast selection; next isolated Wasmtime engine and resource-negative probe.

2026-12-03 — #28 fixed Wasmtime engine qualification PASSED run 47071826231, job 144132918419, exact head a57a96b8325eeca9af38fa743d0b00e6b035d57a. 29 controller tests; all 40 Node and all 40 Wasmtime fixed cases passed against independent reference data; all five engine-level resource/import canaries passed (fuel, epoch, stack, memory, imports). Optimized host build 122s, fixed 65,548,603-byte guest compilation 68.411s, previous 600s timeout resolved without relaxing any limits. Evidence artifact 15703055973. Wasmtime is qualified for this Linux fixed-fixture experiment only; actual Python capability/resource canaries, trusted CAD transaction, arbitrary source and Windows/plugin acceptance remain separate. No native lock/consumer pin change. Restore fast selection; continue #31.

2026-12-03 — #31 fixed Python capability gate PASSED Linux run 47073971110, job 144140262123, exact head 910b0bc6501c3f35d5d7e7d341a5c7d8680fcff4. All 40 baseline Node fixtures, 41 Wasmtime fixtures (40 baseline plus fixed seven-operation Python capability denial), five engine canaries and independent host-side assertions passed. Host sentinel/module unchanged, no marker created, no loopback connection accepted. Guest compilation 41.026s. Evidence 15704305980. No arbitrary source, CAD callbacks, Python resource-exhaustion or Windows/plugin qualification. Restore fast selection; next fixed resource-negative gate. Native and consumer locks/pins unchanged.

2026-12-03 — #33 fixed Python resource exhaustion PASSED Linux run 47078067897, job 144154439263, exact head c70349c80ef92c702873320b3dbe202a371e94f7, artifact 15705018911. 35 controller tests, 40 Node cases, 41 baseline/capability Wasmtime cases, five engine canaries and four post-bootstrap Python resource probes with fresh-store recovery passed. Fuel exhausted at 10 billion units in 1735 ms; independent epoch interrupted in 3000 ms; memory limiter denied growth to 106758144 bytes (observed 98304000, cap 100663296) in 563 ms; Python RecursionError returned normally in 550 ms. Host-side capability assertions retained. Initial failing 1-billion canary budget replaced by existing normal cap; no production limits relaxed. No arbitrary Python, trusted CAD transaction, Windows/plugin qualification or native/consumer pin changes. Restore fast selection.

2026-12-03 — #35 isolated fixed Box transaction contract PASSED Linux fast 47080408317, job 144162548627, exact head fb5f2405128f3c835835cbd9f966572da7432e19. 35 controller tests and 7 core Rust tests (six new policy tests) green. Strict bounded JSON, exact literal Box/measure order, fatal latch, timeout/host/guest failures, independent reopened geometry and desktop binding, one-shot authorization tested with synthetic events. No actual CAD, guest callbacks, arbitrary source, pin/lock or production change. Next real adapter must enforce callback deadlines, cleanup and bind measured file to publication; no sandbox claim.

2026-12-03 — #39 fixed Wasmtime staging callback ABI qualified on Linux: 18 fixed WAT cases with a synthetic peer, strict bounded guest-memory checks, exact typed import, latched failure and shared staged Box transaction policy. Runs 47081919200 and 47082904338 passed; the second includes independent reply bytes and unchanged output checks. This is not a Python/CAD callback or production sandbox qualification. No lock or consumer pin changes. Restore fast selection; next scope is fixed Python callback integration and independently bounded native transport before real staged publication.

2026-12-03 — #37 Step0061 native Linux/Windows 47081137283 and fixed WASM resource gate 47082791643 PASSED. Exact frozen 158 modules / 36 IR pairs, 44 Node, 45 Wasmtime baseline+capability, five engine and four post-bootstrap resource cases. Artifact 15707319249, job 144170817035. Reconciled onto #40 (fixed WAT ABI) with disjoint code changes. No actual CAD/consumer qualification or arbitrary Python authorization. Restore fast selection; combined Remote acceptance follows.

2026-12-03 — #41 fixed Python staging callback qualification PASSED Linux run 47088472411, job 144190788941, exact head 0c5a37509b45afb7d49599b2bde81afb16a5c806. All 40 controller tests, 18 WAT regression cases and nine actual RustPython/Forge fixed cases passed under unchanged resource caps. Only the opt-in guest dev optimization is changed to level 1; the ordinary zero-import guest remains unchanged. Actual named Box calls reach the existing bounded ABI and synthetic peer; caught denials never override host latch. No actual CAD or arbitrary Python authorization. Restore fast selection; real bounded transport and staged saved-file verification remain separate.

2026-12-03 — #43 Step0062 native Linux/Windows 47087725448 and fixed WASM resource gate 47089503144 PASSED. Exact frozen 158 modules, 36 unchanged committed IR pairs plus independent Bolted Flange CPython reference; 45 Node, 46 Wasmtime baseline+capability, five engine and four post-bootstrap Python resource cases. WASM job 144194358698. Reconciled disjoint #42 fixed Python callback code. The #42 full fixed callback gate used Step0061; repeat that separate experiment at a meaningful new checkpoint. No actual CAD or arbitrary source qualification. Restore fast selection; Remote combined CAD acceptance follows.

2026-12-03 — #45 native Linux/Windows run 47095518963 (head fc227a5178d829694f92fd091a76a941b76cd30e) and Linux fixed Wasmtime resource gate 47104084117 (head 7f617cfe7fdbc1f8be79804f342e306555776425, job 144245110077, artifact 15718965391) passed. 40 controller tests, exact Step0063 frozen 158 modules, 41 reference cases, fixed Node/Wasmtime and resource policy qualification. Restore fast. No CAD geometry, arbitrary execution or new consumer pin until Remote acceptance.

2026-12-03 — #48 exact head e6b366815f355f884a0c74c00b64cbd530d10ec8 passed Linux wasmtime-source-input run 47162732927, job 144454415101, artifact 15755850370. 41 controller tests and 49 actual host-provided source cases (41 independent Step0063 IR references, seven diagnostic/Unicode/output cases, seven-capability probe in one model), malformed UTF-8/blank/reservation/seed/reuse rejection, infinite model resource trap, fresh recovery, independent host canaries unchanged. No bundled fixture source in the new module, zero imports, exact typed export inventory; lockfiles unchanged. Compile-only; no CAD callback or publication and no production security claim. Restore fast; next reconcile #50 host extraction and connect actual CAD adapter. Native runtime is temporary; both local and Assistant source will use the shared WASM runtime. No consumer pin change until the integrated milestone passes.

2026-12-03 — Integrated dynamic source + checked callback host qualified at 4a87627a272be39989ce1fab0157be8d181adfa8, run 47172912659, job 144490851983: combined fixed and dynamic gate passed. Synthetic peer only; no real desktop publication or production Run permission. Restore fast. Next consumer integration is Remote #124 (independently qualified fixed actual CAD gate), then combine dynamic source with real CAD.


## Archived docs/plan.md

# Development plan

| Step | Scope | Acceptance |
| --- | --- | --- |
| 0001A | Generic CI and build controller, exact plugin source inventory | Linux fast tests, no interpreter compile |
| 0001B | Portable runtime crate, minimal RustPython and same frozen stdlib | Linux native runtime tests, shared source/IR/log/diagnostics and stub host |
| 0001C | WASM build and plugin adapter | Preserve fixed-fixture sandbox, existing 39-case host gate and rollback |
| 0001D | Native Remote adapter | Same crate/source/IR, actual CAD and desktop qualification |
| 0001E | Release | Explicit native and WASM qualification, versioned consumer pins |

Do not start a cross-platform gate until Linux succeeds. Known source-location failure is tracked separately and remains strict. No production release or consumer migration has been authorized yet.

Step0001A: fast gate passed twice (46897411687, 46897816003), Linux only. Verified Cargo.lock committed; normal builds cannot generate a new lock. Next: isolated 0001B native interpreter gate. No WASM/Remote/plugin qualification claimed.

0001B current: common Native interpreter, IR, parameter, output and scripted host execution/denial passed in 46900353902. Strict diagnostics still fails. Investigate pinned upstream fixes using the separate diagnostics profile; do not treat that result as a green runtime gate. Next, decide a compatible shared interpreter upgrade/backport before qualifying WASM and consumer adapters.

Preview order clarified 2026-12-02: prioritize native shared runtime → Remote real CLI geometry → Linux desktop → Windows preview. WASM/plugin adaptation can follow the native preview; both adapters must qualify before the shared production release. The 0.6.0 candidate passed 11/11 embedded IR models and 4/5 strict diagnostic cases; try the immutable upstream syntax-range fix, retain exact diagnostic gate. No production migration or release yet.

0001B native runtime completed on Linux: 46908688816, qualified commit 6f92d9a707adcdb7b1d636072eadffe4e82152fb, 7/7 Rust tests including 11/11 original model IR parity, 5/5 raw AST cases and 5/5 strict Forge diagnostic cases. Proceed to native Remote adapter/preview in its repository. WASM and production release remain open.

2026-12-03 — Step0056 (#20): Forge DEV #238 merged at a19f64cadac20eaa687d1d0094aa9c4fb2308638 after read-only run 47053498554 passed. Pin 149 Python files and 32 independent IR cases (retain 28; add ellipse, regular polygon, rounded rectangle and mounting rail). Linux and Windows runtime qualification required. Actual Remote consumer plate/Bracket native acceptance is separate; no consumer pin before both runtime platforms pass.

2026-12-03 — Step0056 #21 qualified both OSes in 47054815474 (32 CPython/embedded IR cases, seven Rust tests each); exact tree merged at 28d0d5b78420bfc31dd6319f6dfb4d4b76e65d62. Remote #27 now uses that qualified pin. Sandbox #8 design rebased to the new baseline; root ModelIR remains inspection-only and guest success must never authorize publication. Separate fixed-source import/bootstrap feasibility remains next; no untrusted execution or WASM qualification claimed.

2026-12-03 — #22 starts isolated fixed-source WASM bootstrap. Separate experimental manifest/lock; first resolve lock from qualified native lock seed, commit it, then compile locked wasm32-unknown-unknown VM only and inspect imports before executing fixed trusted source under Node's built-in engine. No user source, Forge, CAD, WASI or production engine qualification in this milestone. Native runtime unchanged.

2026-12-03 — #22 lock bootstrap run 47061008053 passed 22 Python tests and locked Cargo metadata. Recovered exact generated lock from job log markers, compared package name/version/source/checksum against native lock: 222 probe packages, 279 native packages; only new local probe root, unrelated packages pruned, no common identity changes. Commit probe lock and select wasm-probe. Actual wasm compilation/bootstrap pending.

## Archived docs/developer_manual.md

# Developer manual — Forge Runtime

## Responsibility and boundaries

This Rust crate embeds one exact RustPython/Forge implementation for consumers. Its public surface is defined in src/lib.rs and src/contract.rs: Request, Host, HostError, RuntimeError, MAX_SOURCE_BYTES and, with the interpreter feature, compile and execute. UI, MCP/WIT transport, permissions, transaction boundaries, worker process lifecycle and publication belong to the consumer. Native accepts trusted local source only and is not a security sandbox. WASM currently returns a not-qualified error; do not extend the plugin's fixed-fixture policy implicitly.

## Reproduce the pinned library

Use Git, CPython 3.12, Rust 1.99.1 and the relevant native toolchain. On Linux install libffi development headers if required by the native dependency toolchain. No CAD installation is needed for runtime tests. From a checkout at the exact intended commit:

```sh
python -m pip install -r requirements-build.txt
python modules/ci/run.py --dry-run
python modules/ci/run.py --profile fast
python modules/ci/run.py --profile runtime
```

Root ci.yml is durable policy; build.yml is selection only. The runtime profile validates the committed lock, obtains verified source blobs, applies the exact compatibility patches, generates independent CPython references, and runs the embedded interpreter tests. It does not patch Forge. To prepare only sources for an external consumer, use:

```sh
python modules/ci/run.py --profile fast --action prepare-forge
```

Keep runtime/sources.json (exact upstream commits, paths, blobs, sizes), patches/rustpython/portable.json and Cargo.lock under review. Do not silently refresh any of them. The previous qualified Linux interpreter is RustPython 0.6.1 development commit a40334179123949fbeef1cdc7557539c06cd187b. The new qualified upstream revision is a38bf3b54f78e3346f5a64e8b1201caeea4cc14b (Windows minimal host_env correction, plus three exact Windows codecs in the frozen inventory). Exact dependency pins in ci.yml. Frozen Python files are generated under src/frozen; do not commit generated files or substitute system Python for the embedded test.

## Consumer contract

Use an immutable qualified runtime checkout, enable feature interpreter in the consumer's Cargo dependency, prepare its frozen sources before compilation and validate the consumer lock against the runtime policy. The Remote preview qualification now pins 9ae31c56bcc7a5ff561f39621c04bdc9aa6b1840 (Linux and Windows runtime qualification run 46921703050). A newer commit is not automatically a qualified replacement.

Request.source is nonempty UTF-8 of at most 64 KiB; Request.filename is a stable nonempty identity of at most 1024 bytes with no NUL. The returned diagnostic uses that identity, which can be a document URI instead of a disk path.

Example compile-only call (the native consumer owns the worker stack and lifecycle):

```rust
use forge_runtime::{compile, Request};

fn main() -> Result<(), String> {
    let source = "from forge import Box\nmodel = Box(20, 10, 5)\n";
    let result = std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            compile(&Request {
                source,
                filename: "document://example/model.py",
            }).map_err(|error| error.0)
        })
        .map_err(|error| error.to_string())?
        .join()
        .map_err(|_| "Interpreter thread panicked".to_owned())??;
    println!("{result}");
    if result["ok"] != true {
        return Err("Model compilation failed; inspect diagnostic".into());
    }
    Ok(())
}
```

compile evaluates trusted model source and returns IR, not actual geometry. execute takes an Rc<dyn Host> created on the worker thread and returns model results based on the host. A Host implementation must authorize each command and distinguish HostError::PermissionDenied from HostError::CommandFailed. The runtime does not make authorization decisions or implement CAD rollback; never treat an arbitrary host callback as permission to mutate a real design. Do not use a scripted success peer for production CAD. The consumer must own timeouts, process cleanup and transaction/staging policy. The 32 MiB native worker stack is the tested adapter setting; stack/recursion safety checks remain enabled.

There are two failure layers: a Rust RuntimeError indicates a boundary/runtime failure; a returned JSON object with ok=false contains model-level diagnostic information. Check both. Keep bounded stdout/stderr log evidence distinct from the JSON protocol. On a model error, do not publish partial geometry. Do not infer native geometric acceptance from compile, a stub or a reference comparison.

## Qualification

| Profile | Purpose |
| --- | --- |
| plan | Python build/controller tests |
| fast | Locked core contract, no embedded interpreter |
| runtime | Frozen sources, CPython parity, embedded runtime and strict diagnostics |
| diagnostics | Linux official upstream comparison experiment; not the embedded gate |
| preview | Linux runtime first, then Windows runtime only |
| qualify | Linux runtime first, then Windows/macOS when explicitly required |

The strict native gate includes seven Rust tests (one contract unit and six interpreter tests), independent CPython parity for eleven pinned models, five raw AST location cases and five strict Forge error-location cases. See build/report.json, build/sources.json and build/ir-references.json. Keep per-run evidence. Actual geometry and desktop behavior are validated separately by the Remote/host adapter. WASM, plugin permissions, entropy and rollback require their own gates before a shared production release.

## Change workflow

Read AGENTS.md, docs/plan.md, docs/handoff.md and the applicable approved change. Use short-lived branches into dev, retain exact evidence, and keep main stable. CI structure is shared with Remote; keep generic GitHub actions free of application-specific logic. Do not merge a failing qualification or upgrade a consumer pin solely because documentation changed.

## Reproducible checkout

Use LF for tracked text files, including on Windows. The repository .gitattributes enforces this for fresh checkouts. Build input tests detect CRLF in the local sources that feed frozen Python and Cargo; do not normalize upstream downloaded blobs, whose exact Git hashes are verified.

## Independent platform builds

Actions → CI remains the normal configured qualification from build.yml. Actions → Build → Run workflow is independent: select a branch, platform (linux, windows, linux-windows, all), and compatible profile. Use preview for Windows or Linux+Windows, qualify for all. Every selected runner executes its own complete plan; no planning runner or Linux prerequisite. Unsupported combinations fail explicitly. The Build workflow cannot replace required CI checks.

For an open PR, explicitly adding a label also triggers the independent Build workflow once: build:linux follows build.yml on Linux; build:windows and build:linux-windows select preview; build:all selects qualify. Remove and re-add the label to request another build. Ordinary PR events still use CI, and independent builds never cancel CI. For a full qualification retain matching revision evidence for every required gate. Publication can be independent of compilation where applicable; no Pages publication is implemented here.

## Rust cache identity

The CI action creates a deterministic, isolated RUSTUP_HOME under the disposable runner temporary directory, installs the configured Rust compiler, and checks that no unrelated installed toolchain can influence the Rust cache key. Local builds and developer toolchains are unaffected. The cache still uses the normal compiler/host, lock and environment hashes. PR-ref scope remains separate; benchmark reuse on the same ref and after trusted default-branch cache warming. No dependency or consumer pin is changed.

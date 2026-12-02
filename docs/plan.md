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

2026-12-02 — Native Remote consumer full Linux qualification passed at Remote commit f519ae5f, run 46918635316, using the unchanged qualified runtime pin 6f92d9a707adcdb7b1d636072eadffe4e82152fb. Independent real SolidCraft measurement, original-tab preservation, invalid-source revision check and GUI screenshots passed. Windows platform qualification is running in that Remote workflow. This is native consumer evidence, not standalone WASM/plugin qualification or a library release. Keep the existing consumer pin until a new qualified runtime revision is explicitly needed.

2026-12-02 — Windows Remote job 143595088286 in run 46918635316 failed only at compiling RustPython host_env (wmi.rs imports feature-disabled ctypes). Upstream #9000 fixes exactly this at a38bf3b54f78e3346f5a64e8b1201caeea4cc14b, five commits after the parser fix. See docs/changes/0005-windows-host-env.md. New pin candidate preserves all source blobs and registry dependency versions; qualify common runtime on Linux then Windows before updating Remote. No ctypes/host capability expansion.

2026-12-02 — Shared candidate be6f6c7 Linux green in 46920300543 (7/7 Rust tests, 11/11 CPython references, strict diagnostics; artifact 15627241781). Independently compared old/new evidence ZIPs: only git identity changed in the 279-package lock, all 185 frozen .py file hashes, patch evidence and 11 IR references identical. Upstream run 37637763008 also passed its explicit Windows host_env-without-ctypes check. Windows job 143600814771 now compiled the actual runtime successfully with --locked; all 10 controller tests and 11 CPython references passed, raw AST and contract passed, but five embedded tests failed at import encodings: missing encodings._win_cp_codecs, required unconditionally on sys.platform == 'win32'. Add three exact upstream Windows codec modules (mandatory helper plus mbcs/oem wrappers for native Windows codec APIs) to the shared, OS-independent frozen inventory; retain every existing blob and compatibility patch. Add actual Windows cp1252 and mbcs/oem ASCII round-trip assertions to the existing imports test. No new Rust dependency or capability change. Retry Linux then Windows. Remote pin remains on old qualified revision until the exact corrected runtime passes both.

2026-12-02 — Native Windows repair and codecs fully qualified at 9ae31c56bcc7a5ff561f39621c04bdc9aa6b1840 in run 46921703050, Linux job 143604689208 and Windows job 143605491313. Both passed 10 controller tests, 7/7 Rust tests including 11/11 CPython reference models, five raw AST cases and five strict Forge diagnostics. Windows codec round-trip assertions passed as part of portable_imports_and_host_scope. Evidence artifacts 15627802229 (Linux) and 15627407821 (Windows). Remote now pins this exact commit for full Linux + Windows portable preview qualification. Reset routine library build selection to fast; no runtime source or dependency change in this evidence update. WASM/plugin and production release remain separate.

# Change 0005 — Windows minimal host_env upstream correction


## Evidence and decision

Remote preview run 46918635316 passed Linux full at f519ae5f, including exact desktop geometry and packaging. Windows job 143595088286 passed 10 controller tests, 8 core tests (Unix-only symlink case excluded), 2 stdio tests and frozen source preparation, but failed compiling rustpython-host_env: five E0432/E0433 errors in wmi.rs refer to the optional ctypes module despite no ctypes feature.

Upstream RustPython PR #9000 directly fixes this exact defect: a38bf3b54f78e3346f5a64e8b1201caeea4cc14b (2026-10-07). It is only five commits ahead of the existing parser-fix pin; none of those commits changes a Cargo.toml or any of the selected 79 Python stdlib files. They include WASI signal work, upstream lock-only cc update, round/index protocol fixes and the Windows correction. The existing Forge Step0040 source, stdlib blob hashes, compatibility patches, Rust toolchain, BigInt/Ruff versions and existing registry dependency lock stay unchanged. Update the git source identity in the committed lock for the exact new revision; locked Cargo validation must pass. If it does not, retain failure and perform explicit lock maintenance, not silent regeneration.

Do not enable ctypes, add libffi as a Windows dependency, widen host capabilities or patch Cargo's registry checkout. The upstream fix decouples Windows BSTR helpers from optional ctypes.

## Acceptance

1. Shared runtime: Linux first, existing 7 Rust tests including 11 CPython IR models, 5 raw AST cases, 5 strict diagnostics. On Linux success run the same runtime gate on Windows only. No macOS or WASM gate in this preview repair.
2. Keep Remote's previously qualified pin unchanged until the new library candidate passes Linux and Windows.
3. Then update the Remote exact pin and corresponding git source identities in its locked consumer graph. Rerun full Linux then Windows native geometry and portable packaging. Manual Windows GUI acceptance remains outstanding.
4. No production release or weakening of existing checks.

2026-12-02 — Shared candidate be6f6c7 Linux green in 46920300543 (7/7 Rust tests, 11/11 CPython references, strict diagnostics; artifact 15627241781). Independently compared old/new evidence ZIPs: only git identity changed in the 279-package lock, all 185 frozen .py file hashes, patch evidence and 11 IR references identical. Upstream run 37637763008 also passed its explicit Windows host_env-without-ctypes check. Windows job 143600814771 now compiled the actual runtime successfully with --locked; all 10 controller tests and 11 CPython references passed, raw AST and contract passed, but five embedded tests failed at import encodings: missing encodings._win_cp_codecs, required unconditionally on sys.platform == 'win32'. Add three exact upstream Windows codec modules (mandatory helper plus mbcs/oem wrappers for native Windows codec APIs) to the shared, OS-independent frozen inventory; retain every existing blob and compatibility patch. Add actual Windows cp1252 and mbcs/oem ASCII round-trip assertions to the existing imports test. No new Rust dependency or capability change. Retry Linux then Windows. Remote pin remains on old qualified revision until the exact corrected runtime passes both.

2026-12-02 — Native Windows repair and codecs fully qualified at 9ae31c56bcc7a5ff561f39621c04bdc9aa6b1840 in run 46921703050, Linux job 143604689208 and Windows job 143605491313. Both passed 10 controller tests, 7/7 Rust tests including 11/11 CPython reference models, five raw AST cases and five strict Forge diagnostics. Windows codec round-trip assertions passed as part of portable_imports_and_host_scope. Evidence artifacts 15627802229 (Linux) and 15627407821 (Windows). Remote now pins this exact commit for full Linux + Windows portable preview qualification. Reset routine library build selection to fast; no runtime source or dependency change in this evidence update. WASM/plugin and production release remain separate.

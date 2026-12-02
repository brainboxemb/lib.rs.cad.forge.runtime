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

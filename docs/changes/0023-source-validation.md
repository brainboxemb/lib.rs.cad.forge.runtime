# Change 0023 — Source validation first slice (#55)

Introduced in [commit ae42c339](https://github.com/brainboxemb/lib.rs.cad.forge.runtime/commit/ae42c339). Original file: `source-validation.md`.

The actual Windows Codex model used syntactically valid Python with guessed
Forge symbols. Python syntax and Forge API/IR validity must be distinct.
Add a pure syntax/compile-only operation to the existing zero-import
source-input guest, with no second Python implementation and no native
execution fallback. The pinned RustPython compiler is already linked:
compile to a code object and discard it without creating a VM, importing
modules, evaluating authored code or making callbacks. The same 64 KiB
input buffer is consumed once by either forge_source_check or
forge_source_run; both reject reuse and no staging callback guest exposes
the new export. Existing Wasmtime fuel, memory, stack, epoch and result
bounds apply without change. Blank nonempty text is valid Python, not
a valid Forge model; the zero-length ABI denial stays in place. The
first result contract separates syntax diagnostics from IR, uses
1-based source positions and explicit unavailable for compiler recursion
limit. Parse positions use upstream Unicode scalar columns; codegen
locations are UTF-8 byte columns converted only where reliable.
No claim of all CPython diagnostic parity or API semantic validation.

Qualification uses the existing 49 dynamic source regressions and host
canaries unchanged, adding ten syntax-only cases independently compiled
by CPython (valid model, guessed API is valid Python, raise/loop/write
must not execute, blank, missing bracket, Unicode bracket, indent, return
outside function). Verify error locations and output stage; prove both
entrypoints cannot be reused or mixed in one guest instance. Zero imports
and exact six-export inventory; staged ABI remains exact five-export
inventory. No lock or upstream Forge changes. Initial branch uses accepted
S63 because S77 qualification #56 is in flight; reconcile to S77 before
final integration. Next: conservative static API validator based on
Forge DEV's generated modeling contract, then reusable Wasmtime zero-import
IR validation adapter and revision-aware Remote diagnostics. Do not expose
model_validate or execution until their respective boundary gates pass.

2026-12-03: S63 syntax-only qualification run 47196482091 passed (artifact 15770724415). S77 runtime #56 merged as 3a63dfaa8a54862d0037026d8d95ea4b1d8dd5f0 after full Wasmtime qualification 47196656664. Integrate the exact syntax implementation onto S77 and update the dynamic baseline to 57 (49 upstream references plus eight diagnostics/capability cases); retain ten syntax cases and the combined wasmtime-qualify profile, including staged callback ABI. No production authorization.

# Fixed WASM diagnostic parity (#26)

Extend the qualified 32-case fixture experiment with five native diagnostic contracts, independent CPython raw AST positions, Unicode and bounded logging. The fixed guest still accepts only an index and seed, never source input or CAD calls; host expectations are not compiled into the guest. Preserve exact lock, source inventory and export restrictions. Run all 40 cases under Node; no production sandbox qualification.

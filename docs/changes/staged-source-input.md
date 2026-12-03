# Dynamic source with checked staged callbacks (#52)

This qualification combines the source-input ABI (#49) and the reusable host (#51) in the same VM and the same typed StagePeer. The combined module has only forge_stage.call as an import. Both fixed and dynamic modes share Wasmtime configuration, callback checks, deadlines, transaction and result checks. No new dependencies or lock changes.

The first dynamic gate supplies two distinct literal Box models and exercises syntax error, caught denied command, invalid input and fresh recovery against a synthetic peer. Real CAD is qualified in Remote #124. The initial typed command subset remains Box/measure, not the general Forge backend. No desktop publication and no production Run gate.

The dynamic-source CI profile is independent of the existing fixed callback and compile-only source gates. The synthetic peer computes replies from validated source-derived box dimensions; it is not evidence that SolidCraft executed a model. Reconcile this branch with dev after #51 is qualified and merged, then repeat applicable gates.

# Avoid rebuilding the Forge WASM dependencies for each ABI variant

Measured from reusable validator run 47201221949: the fixed resource
action compiled 317 crate units (265 unique crate names); the subsequent
source-input action compiled 169 units, including 163 crate names that
had already been compiled in the preceding action. RustPython, stdlib,
compiler, parser and bigint were among the duplicated dependencies.
The fixed fixture guest used Cargo dev opt-level 0; dynamic and staged
guests used opt-level 1. This invalidated the shared target fingerprint.

Use one explicit guest build environment with opt-level 1 (already
qualified for dynamic and staged variants), same target directory and
exact existing entropy-denial/linker memory/stack flags. Keep each
separate guest feature set and each exact ABI, independent reference,
resource/capability/callback test. Do not combine ABI variants or cache
qualification results. The fixed guest binary changes, so require the
complete Wasmtime qualification, including resource/fuel/epoch/stack
canaries and all independent model references. Measure the actual
compiler output and duration; cold cache, runner and dependency versions
can affect comparisons. No lock change.
Stacked on CI #60; do not merge until parent and full new gate.

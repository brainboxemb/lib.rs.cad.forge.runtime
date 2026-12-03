# Fixed Python capability canaries (#31)

Status: preparatory contract and host-side tests only. Depends on the exact Wasmtime fixed-fixture qualification (#28/#29). No interpreter or lock changes, no arbitrary Python input, no host callbacks, and no new consumer pin.

The canary generator emits one raw fixed interpreter fixture using trusted harness-selected temporary paths, actual ephemeral loopback port and CI Python executable. It checks seven separate operations. It never bundles the host-only secret. A successful operation, unexpected exception or missing operation fails; the trusted host separately verifies sentinel/module bytes, absent write marker and no socket connection. The context manager must surround the entire later guest build and Wasmtime run; pass its environment only to the Wasmtime child. Do not execute this probe under native CPython, which deliberately has host capabilities. The fast tests only compile the fixed source syntax and exercise the host-side checks.

Next integration: retain the existing 40 exact reference cases, add this bounded fixture in an explicitly selected isolated qualification profile, and check its result independently in the host. Keep no imports, fresh stores, limits, and existing five WAT engine canaries. Avoid changing the normal Node/Wasmtime gates or accepting an unexpected trap as a capability denial. A separate later resource milestone must demonstrate actual Python loop/allocation/recursion termination after VM bootstrap. No qualified sandbox claim until all relevant gates and trusted transaction acceptance pass.

Linux-only native-library canary for now; a later Windows qualification must use the corresponding native library target and verified host checks. No external service or real user files are involved.

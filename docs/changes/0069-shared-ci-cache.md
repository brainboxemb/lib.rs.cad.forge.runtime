# Generic shared input cache (#69)

Companion to Remote #151. Preserve identical generic composite action.
An optional action-selected cache group has an exact key derived from
explicit string identity fields and path inventory, not the current
build profile. OS and architecture are part of the composite action key.
No fallback key. Runtime config does not select this group, so existing
cache behavior and all build/qualification actions remain unchanged.
Controller tests cover absent, active, changed identity and overlap.

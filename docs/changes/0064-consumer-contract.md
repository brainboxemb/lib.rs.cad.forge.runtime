# Change 0064 — Consumer contract and generic execution transport

Refs #73, Remote #123/#157. Maintainer approved direction 2026-12-04 after rejecting feature-by-feature runtime work. #117 closed without merge; its evidence remains in history. Read [consumer API](../api.md) and [observability](../observability.md) first.

P0: implement and qualify one backend-neutral facade over existing WASM execution lifecycle; strict envelope/limits, consumer-owned command authorization, typed report and live ordered callback events. No CAD-specific types, effects, ownership, schema mirror or geometry. Public probes and independent Cargo consumer with exact guest identity. Keep existing source/lock pins, current qualified legacy consumer routes and security limits; no implicit permission increase. Document actual API and unsupported features. On independent Linux/Windows acceptance, promote and hand off to Remote before any optional improvements.

P1: remove superseded CAD-specific library interfaces after consumer migration; retain relevant tests/history. Reuse existing Forge examples for qualification, not implementation. No production authorization, dependency upgrade or release.

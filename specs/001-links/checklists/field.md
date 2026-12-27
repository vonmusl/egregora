# Field Checklist: Links

**Purpose**: what only a real network confirms. The code does each of these, and neither loopback nor
the simulated network of the test suite can show it: the adapter's tests run two cygnus endpoints on
loopback, with no relay and one path. This list is not a gate: `/speckit-implement` leaves it out of
its count of open boxes.
**Feature**: [spec.md](../spec.md)

## cygnus's adapter

- [ ] CHK001 FR-012 — Two members behind NATs that hole punching cannot cross link through a relay, and each end reports the link's path `Relayed`
- [ ] CHK002 FR-012 — A link that opens through a relay and then finds a direct path reports `Relayed`, then `Direct`, and its new round-trip time
- [ ] CHK003 SC-001 — Two members on one local network, each on a small board, open a link and agree on their hellos in under 200 ms

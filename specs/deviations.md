# Specification Deviations

**Every requirement the specification demands and the code does not meet yet — one row each. The list is empty before any new feature starts.**

---

## 📐 How this list is used

🧭 A **specification deviation** is a functional requirement in the `[pending]` state: the specification says the system MUST do it, and the code does not do it yet. It is written in two places that move together — the requirement's state in its domain's `spec.md`, and its row here — and `tests/contracts/spec-format.sh` refuses one without the other.

🚦 **This list MUST be empty before any new feature starts**, and before any specification is extended (constitution, "Specification deviations come first"). A deviation closes in one of two ways: the code comes to meet the requirement, or the maintainer changes the requirement and the code meets the new text on the same branch. **The row leaves in the same commit that changes the requirement's state.**

🔍 Code found breaking an `[implemented]` requirement is a deviation found: the requirement goes back to `[pending]`, gets its row here, and is fixed first. Only the maintainer opens a deviation on purpose.

---

## 📋 Open deviations

| Specification | Requirement | What the specification requires | What the code does today | Why it is open |
|---|---|---|---|---|
| `001-links` | FR-001 | A core with no input or output; networks reached through adapters | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `001-links` | FR-002 | Adapters and links that lack a required capability refused | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `001-links` | FR-003 | Optional capabilities used, or done without as *The contract* says | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `001-links` | FR-004 | The adapter interface | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `001-links` | FR-005 | Addresses opaque, bounded | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `001-links` | FR-006 | No link but through the adapter; admission the network layer's | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `001-links` | FR-007 | One link per member; the member's own key refused | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `001-links` | FR-008 | The hello: group and versions, with its deadline | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `001-links` | FR-009 | Typed messages in the deterministic encoding of RFC 8949 | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `001-links` | FR-010 | Message size and rate bounds per link | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `001-links` | FR-011 | The simulated network, deterministic from a seed | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `001-links` | FR-012 | lynx's adapter | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `001-links` | FR-013 | One core per group | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `001-links` | FR-014 | Typed errors of starting, dialing, opening, hello, sending and receiving | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `002-views` | FR-001 | Joining through contacts, by random walks | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `002-views` | FR-002 | The active view, bounded and mutual | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `002-views` | FR-003 | The reserve, bounded, fed by events alone: joins, ended links, contacts | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `002-views` | FR-004 | A failed neighbour replaced from the reserve, by priority, high only once | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `002-views` | FR-005 | The back-off before dialing again | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `002-views` | FR-006 | The reserve dialed while the active view has room; no periodic message | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `002-views` | FR-007 | Goodbye on leaving | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `002-views` | FR-008 | Named members are hints until proven | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `002-views` | FR-009 | The views as a subscription | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `002-views` | FR-010 | Bounds of views and joins; configuration validated whole | egregor has no code yet | New feature 001-links-and-views; closes on its branch |
| `002-views` | FR-011 | Typed errors of joining, taking, dropping, asking, dialing and leaving | egregor has no code yet | New feature 001-links-and-views; closes on its branch |

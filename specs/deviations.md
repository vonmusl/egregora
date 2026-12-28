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
| `001-links` | FR-003 | Each new optional capability used where given — streams the receiver stops, flow control, datagrams — and the table's fallback without it | Uses only one stream, a round-trip time and a path class | Born in step 0.3, closes on its branch |
| `001-links` | FR-004 | The adapter interface opens a body's stream at a priority, stops one, reports a body's header, bytes and end, sends and reports datagrams, and gives the largest datagram now | The interface carries whole messages on a link only | Born in step 0.3, closes on its branch |
| `001-links` | FR-010 | A message bounded by its type, a body by the group's body bound; checked before decoding against every type its stream may carry | Every message refused over 64 KiB | Born in step 0.3, closes on its branch |
| `001-links` | FR-011 | The simulated network models streams and priorities, stops, flow-control windows, bandwidth, and lossy datagrams on paths whose size changes | Whole messages on one ordered channel per link | Born in step 0.3, closes on its branch |
| `001-links` | FR-012 | cygnus's adapter: a stream per body at its priority, cut to the message ceiling, stopped on demand; flow control; datagrams sized by cygnus | One stream per link, whole messages, no datagrams | Born in step 0.3, closes on its branch |
| `001-links` | FR-015 | The hop pair numbers the link's stream only; bodies' streams and datagrams numbered as 004-delivery says | Every message on a link carries the hop pair | Born in step 0.3, closes on its branch |
| `001-links` | FR-016 | What waits for a full link waits in its queues by class | One lane per link, 256 messages and 256 KiB | Born in step 0.3, closes on its branch |
| `003-messages` | FR-001 | Publishing in the delivery class the application gives, a body bounded by the group's body bound | No class; a body bounded by the message size | Born in step 0.3, closes on its branch |
| `003-messages` | FR-002 | The signature covers the delivery class and slot | The signature covers no class | Born in step 0.3, closes on its branch |
| `003-messages` | FR-006 | A message marked applied only once the application's check answered | Marked applied once the judge took its origin | Born in step 0.3, closes on its branch |
| `003-messages` | FR-007 | A copy shown by a body's header prunes the link as a copy of the body does | Only a whole body that comes again prunes | Born in step 0.3, closes on its branch |
| `003-messages` | FR-014 | A body to one neighbour may be marked as one a later message repairs, and is bounded by the group's body bound | Always reliable; bounded by the message size | Born in step 0.3, closes on its branch |
| `003-messages` | FR-019 | A required check of the application's for every message; take, refuse or already held; a message taken passed on and handed over in the same step | No check of the message itself; the judge reads origins only | Born in step 0.3, closes on its branch |
| `003-messages` | FR-020 | The body bound declared by the application at join, required, no default; budgets and bodies kept not below it | The body bound follows from a 64 KiB message | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-001 | Every message has a delivery class: control, or the class the application gives (command, latest value with a slot, event, payload) | No classes | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-002 | A queue per link and class, bounded, sent by priority | One lane per link | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-003 | A full queue: a latest value replaces one of its slot, a body waits as its name, a control message or name finds room or the link closes | A body that does not fit waits as its name in the one lane | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-004 | Control on the link's stream at the highest priority, each body on its own stream at its class's priority, after its header | Everything on one stream | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-005 | A copy stopped after its header, nothing of its body read | A copy is read whole, then dropped | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-006 | Budgets per link and group, a reservation at the header, a body that does not fit stopped and asked for later, one too large refused | No budgets; messages bounded by size alone | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-007 | A reserved body read as it comes, no stream left unread while it waits for room | Whole messages read as they come | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-008 | A body's stream cut frees its reservation and is asked again; more bytes than said, or a broken header, closes the link | No bodies' streams | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-009 | Prunes and marked summaries as datagrams when they fit, numbered in a window of their own | No datagrams | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-010 | One stream: same priority, a body that does not fit read and dropped then asked again; without flow control, a link past the budget closed | One stream, the order messages are given | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-011 | Counts per link and class: sent, replaced, waiting as names, stopped, datagrams sent, sent reliably, refused | Counts per group, no classes | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-012 | The bounds and budgets per group, in range; budgets not below the body bound | No such bounds | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-013 | Typed errors for queue, open, header, take in, datagram | No such operations | Born in step 0.3, closes on its branch |

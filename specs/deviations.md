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
| `001-links` | FR-004 | The adapter interface opens a stream at a priority and writes to it as bytes are ready, stops one, reports a stream's bytes as they come and its end, sends datagrams several at once, and gives the largest datagram now | The interface carries whole messages on a link only | Born in step 0.3, closes on its branch |
| `001-links` | FR-008 | The hello carries the body bound the member declared for the group | The hello names the group and the versions | Born in step 0.3, closes on its branch |
| `001-links` | FR-010 | A message bounded by its type, a body by the group's body bound; checked before decoding against every type its stream may carry | Every message refused over 64 KiB | Born in step 0.3, closes on its branch |
| `001-links` | FR-011 | The simulated network models streams and priorities, stops, flow-control windows, bandwidth, and lossy datagrams on paths whose size changes | Whole messages on one ordered channel per link | Born in step 0.3, closes on its branch |
| `001-links` | FR-012 | cygnus's adapter: a stream per answered body at its priority, written and read as its bytes come, stopped on demand; flow control; datagrams sent and read several at once, a full buffer making the sender wait | One stream per link, whole messages, no datagrams | Born in step 0.3, closes on its branch |
| `001-links` | FR-015 | The hop pair numbers the link's stream only; the streams that answer requests and the datagrams carry none | Every message on a link carries the hop pair | Born in step 0.3, closes on its branch |
| `001-links` | FR-016 | What waits for a full link waits in its queues by class | One lane per link, 256 messages and 256 KiB | Born in step 0.3, closes on its branch |
| `003-messages` | FR-001 | Publishing in the delivery class the application gives, loss-tolerant when it marks it so, a body bounded by the group's body bound | No class; a body bounded by the message size | Born in step 0.3, closes on its branch |
| `003-messages` | FR-002 | The signature covers the delivery class, its slot and the loss-tolerant mark | The signature covers no class | Born in step 0.3, closes on its branch |
| `003-messages` | FR-006 | A message marked applied only once the application's check answered | Marked applied once the judge took its origin | Born in step 0.3, closes on its branch |
| `003-messages` | FR-007 | An applied message pushed to the eager neighbours and named to the others, and to an eager neighbour it was pushed to as a datagram; a copy pushed again, or while it is taken in, prunes | A body pushed whole or named; only a whole body that comes again prunes | Born in step 0.3, closes on its branch |
| `003-messages` | FR-008 | Pushed only when the body is under the path class's bound and, over a link with datagrams, the whole message fits one datagram; named otherwise, to an eager neighbour as one to ask for at once | Pushed when the body is under the path class's bound | Born in step 0.3, closes on its branch |
| `003-messages` | FR-011 | A body asked for only once the budgets have room; a name that follows a pushed datagram waits the safety deadline; one to ask for at once is asked at once | Asked with no budget; a name from the origin's parent asked at once | Born in step 0.3, closes on its branch |
| `003-messages` | FR-014 | A body to one neighbour may be marked loss-tolerant, and is bounded by the group's body bound | Always reliable; bounded by the message size | Born in step 0.3, closes on its branch |
| `003-messages` | FR-019 | A required check of the application's for every message; take, refuse or already held; a message taken passed on and handed over in the same step | No check of the message itself; the judge reads origins only | Born in step 0.3, closes on its branch |
| `003-messages` | FR-020 | The body bound declared by the application at join, required, no default; budgets and bodies kept not below it; a body over it never asked for | The body bound follows from a 64 KiB message | Born in step 0.3, closes on its branch |
| `003-messages` | FR-021 | A published message may be marked loss-tolerant: pushed alone, as a datagram, never named, asked for or kept to answer | Every message is named, and asked for when lost | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-001 | Every message has a delivery class: control, or the class the application gives (command, latest value with a slot, event, payload) | No classes | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-002 | A queue per link and class, bounded, sent by priority | One lane per link | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-003 | A full queue: a latest value replaces one of its slot, a message waits as its name, a control message or name finds room or the link closes | A body that does not fit waits as its name in the one lane | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-004 | Control on the link's own stream at the highest priority, many messages to a write; a message pushed as a datagram named after it to the same neighbour | Everything on one stream, one message at a time | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-005 | A pushed message goes whole as a datagram, several to one, when it fits the path's datagram now; named, to ask for at once, otherwise; never over the neighbour's body bound | No datagrams; bodies pushed on the link's stream | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-006 | Bodies asked for only within budgets per link and group, room set aside at the request; a body over the whole budget or the body bound never asked for | No budgets; messages bounded by size alone | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-007 | A request answered on a stream of its own at the class's priority, streams bounded per link; an asked body read as it comes, no stream left unread | Answers sent whole on the link's stream | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-008 | An asked body's stream stopped when applied another way, replaced by a newer value, or the group left; a cut stream asked again; a wrong answer closes the link | No streams that answer requests | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-009 | Prunes and loss-tolerant messages as datagrams when they fit, never repaired; a loss-tolerant one the link cannot carry dropped and counted | No datagrams | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-010 | One stream: the same priority, asked bodies after their signed fields; a body not asked for, or longer than named, closes the link | One stream, the order messages are given | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-011 | Counts per link and class: pushed, named instead, replaced, waiting; asked, waiting for room, never asked, stopped, cut; datagrams sent and dropped | Counts per group, no classes | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-012 | The bounds and budgets per group, in range; budgets not below the body bound | No such bounds | Born in step 0.3, closes on its branch |
| `004-delivery` | FR-013 | Typed errors for queue, push, ask, answer, take in, datagram | No such operations | Born in step 0.3, closes on its branch |

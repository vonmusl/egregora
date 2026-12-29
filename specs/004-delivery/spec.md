# Specification: Delivery

**Domain**: `004-delivery`

## Purpose and Scope

What a member sends waits by its **delivery class**, travels on the primitive of the network layer that
fits it, and is taken in within the member's **budgets**. egregora's own messages — the hello, the
views, names, requests, prunes — are its control; everything the application publishes or sends is a
**command**, a **latest value**, an **event** or **payload**. Each link has a queue per class, bounded,
and sends from the highest class that has something waiting: a command never waits behind cargo.

Over a link that gives independent streams and datagrams, each kind of traffic takes the primitive that
fits it. The link's own stream, reliable and in order, carries egregora's control at the highest
priority, many messages to a write — names and requests among them, so the repair of the tree never
loses a word. A message whose whole fits one datagram is **pushed** as one, several to a datagram when
they fit, at its class's priority; one that is lost is asked for by its name, which follows it on the
link's stream. A larger body is never pushed: its name goes, and the member that needs it sets its
length aside in its budget, **asks** for it from one neighbour at a time, and reads it as it comes on a
stream of its own, at its class's priority — so a body crosses a link once, a large body never holds up a
command or another body, and no stream is ever left unread. Prunes, and what the application marks
**loss-tolerant**, go as datagrams and are never repaired. A link with one stream gets the same order,
which egregora keeps itself.

**In scope**: the classes, and the class of each message; the queue of each link and class, its bounds,
and what a full queue does; a latest value that replaces an older one; the order of sending; the link's
stream and what it carries; pushing as a datagram; asking for a body, the stream that answers, and
stopping it; the budgets and the room set aside when a body is asked; datagrams for prunes and
loss-tolerant messages; a link with one stream; the counts; the bounds and parameters of each group.

**Out of scope**: the contract, the adapter interface, the hello and the numbering of the link's stream
(`specs/001-links`); which messages exist, the tree, which message is pushed and which named, the
window, the requests and the checks (`specs/003-messages`); the neighbours and the reserve
(`specs/002-views`); the watch's probes, which the watch's own domain sends through this one once it is
specified.

## Normative References

| ID | What it governs in this domain |
|---|---|
| `RFC-9000` | Streams with their own priorities, a stream its receiver stops, and flow control the receiver drives |
| `RFC-9221` | Datagrams: delivered whole or not at all, never resent, no larger than the path carries now, not flow-controlled |
| `RFC-9308` | Data that must stay in order on one stream, independent data on streams of its own, a message read as it comes, and the deadlocks of a stream left unread |
| `LIT-PLUMTREE` | A copy of a body that comes again prunes its link from the origin's tree |
| `NIST-800-53` | Bounds on what a peer can make a member hold, error handling |

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A command is not held up by cargo (Priority: P1)

A member publishes a large payload, then a command. On a slow link, the neighbour applies the command
first, and the payload after it; the link's own messages are never held up by either.

**Why this priority**: on a slow link a command stuck behind a large payload arrives too late to matter
(constitution, Principle VIII).

**Independent Test**: on the simulated network, with streams and datagrams and a slow link, publish a
4 MiB payload and then a command; see the neighbour apply the command before the payload, and the views'
messages and names keep flowing meanwhile; then the same over a link with one stream, where the command
goes before the payload still waiting.

**Acceptance Scenarios**:

1. **Given** a payload body being taken in across a slow link, **When** the member publishes a command,
   **Then** the neighbour applies the command before the payload has crossed
2. **Given** messages of every class waiting for one link, **When** the link can take more, **Then** the
   command goes first, then the latest value, the event and the payload
3. **Given** a large body crossing a link, **When** egregora's own messages wait for that link, **Then**
   they go on the link's stream without waiting for the body

---

### User Story 2 - A member holds no more than its budget (Priority: P1)

A hundred neighbours name large bodies to one member at once, and one names a body larger than
everything the member can hold. The member asks for what its budget has room for, asks for the rest as
room frees, never asks for the one too large, and never holds more than its budgets.

**Why this priority**: an overlay that runs on small boards meets exhaustion first (constitution,
Principle IX); a cap on every message would limit what the application may say and still not bound
memory.

**Independent Test**: on the simulated network, have a hundred neighbours publish large bodies a member
needs, and one a body over the member's whole budget; see the member's bytes being taken in never pass
its budgets, every body but the too large one applied in the end, the too large one never asked for, and
the member's control messages unhindered throughout.

**Acceptance Scenarios**:

1. **Given** a member whose budget is full, **When** another large body is named to it, **Then** the
   member asks for it once the budget has room, and not before
2. **Given** a body longer than the member's whole budget for a link, **When** it is named, **Then** the
   member never asks for it, and counts it
3. **Given** a member taking in bodies to the edge of its budget, **When** a neighbour sends it a view's
   message or a name, **Then** that message is taken at once

---

### User Story 3 - A body crosses a link once (Priority: P1)

Two neighbours name the same large body to a member at once. The member asks one of them, and the other
link carries nothing of it; a small message pushed twice prunes the second link from its origin's tree.

**Why this priority**: a body that crosses a link twice spends the link a small machine has least of
(constitution, Principle V).

**Independent Test**: on the simulated network, have two neighbours name the same 1 MiB body at once;
count the bytes of it each link carried, and see one link carry it and the other none; then have two
neighbours push the same small message, and see the second link pruned from the origin's tree.

**Acceptance Scenarios**:

1. **Given** a member that two neighbours name the same large body to, **When** it asks, **Then** it
   asks one, and asks the other only if the first fails it
2. **Given** a member taking in a body it asked for, **When** the same message comes pushed, or is
   applied by another way, **Then** the stream is stopped and its room freed
3. **Given** a member that already applied a small message, **When** a copy of it comes pushed, **Then**
   the copy is dropped, and the link stops pushing that origin's messages

---

### User Story 4 - The latest value replaces an older one (Priority: P2)

A member publishes many values of the same thing — a reading, a state — faster than a slow link takes
them. Only the latest still waiting crosses the link, and a member taking in an older value stops when a
newer one is named.

**Why this priority**: an older value of something that changed is not worth a link's time (constitution,
Principle VIII).

**Independent Test**: on the simulated network, publish a thousand latest values of one slot to a
neighbour across a slow link, small ones and large ones; see the neighbour apply the last one, the link
carry a small share of them, and the replaced ones counted.

**Acceptance Scenarios**:

1. **Given** a latest value waiting for a link, **When** the same origin publishes a newer one of the
   same slot, **Then** the newer one takes its place and the older one is counted as replaced
2. **Given** latest values of two slots waiting, **When** a newer value of one comes, **Then** the
   other is untouched
3. **Given** a member taking in a large latest value, **When** a newer value of the same origin and
   slot is named to it, **Then** it stops the older one's stream and asks for the newer

---

### User Story 5 - Small messages travel as datagrams, and a lost one is still applied (Priority: P1)

Members push the messages that fit one datagram as datagrams, several to one, and a datagram lost on
the way is asked for by its name, which follows on the link's stream; prunes and loss-tolerant messages
go as datagrams too, and are never repaired.

**Why this priority**: a small message pushed as a datagram costs no stream and is held up by no loss
of another; one the network loses must still reach every member it was published to (constitution,
Principles V and VIII).

**Independent Test**: on the simulated network, with datagrams lost at a rate the test sets and a path
whose largest datagram changes, publish small messages, loss-tolerant ones and large ones in a group of
a hundred; see every message that is not loss-tolerant applied by every member, the lost datagrams asked
for by their names, the loss-tolerant ones lost with their datagrams and never asked for, and the trees
still settle.

**Acceptance Scenarios**:

1. **Given** a link that gives datagrams, **When** a member pushes messages that fit one, **Then** they
   go as datagrams, several to one when they fit
2. **Given** a pushed datagram lost on the way, **When** its name comes on the link's stream, **Then**
   the member asks for it once the safety deadline runs out, and applies it
3. **Given** a message larger than the path's datagram at that moment, **When** it would be pushed,
   **Then** its name goes instead, as one to ask for at once
4. **Given** a loss-tolerant message lost on the way, **When** later messages come, **Then** no member
   asks for it, and the loss is counted where it is seen

---

### User Story 6 - A link with one stream keeps the same order (Priority: P3)

Over a network layer that gives one stream and no more, egregora still sends by class, asks for bodies
within its budget, and drops a copy already held.

**Why this priority**: a group of machines may meet over a serial line or a radio (constitution,
Principle III); the classes must not depend on QUIC.

**Independent Test**: on the simulated network, withhold streams, flow control and datagrams; run the
stories above and see the same order, the same budgets kept, and a link that sends what it was not asked
for closed.

**Acceptance Scenarios**:

1. **Given** a link with one stream, **When** messages of every class wait, **Then** they go by class,
   each asked body after its message's signed fields
2. **Given** a link with one stream, **When** its peer sends a body it was not asked for, or more bytes
   than it named, **Then** the link is closed, naming the protocol broken

### Edge Cases

- A stream that answers a request and ends before its body is whole frees the body's room, and the body
  is asked for from the next announcer.
- A stream that answers a request with another message than the one asked for, a body longer than its
  name said, or fields that do not decode, closes the link, naming the protocol broken.
- A stream whose first bytes do not come within the network layer's opening time is the network
  layer's to close (`specs/001-links`).
- A message sized for the path's datagram that the path no longer carries when it is sent is named
  instead.
- A datagram that does not decode as a value of its type closes the link, naming the protocol broken.
- A pushed message whose body is over the group's body bound is dropped and counted; a member never
  pushes one over the bound its neighbour declared.
- A loss-tolerant message that a link's datagram cannot carry at that moment is dropped for that link,
  and counted.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001** `[pending]` — The system MUST give every message it sends a delivery class: control for its own — the hello, the views, names, requests, prunes and grafts, and saying a body is no longer kept —, and, for a message the application publishes or sends to one neighbour, the class the application gives — a command, a latest value with the slot it is the value of, an event, or payload —, an event when it gives none; a published message carrying its class and slot under its origin's signature (`specs/003-messages` FR-002).
  - **Standard**: —
  - **Code**: —
  - **Test**: —
- **FR-002** `[pending]` — The system MUST keep, for each link, one queue per class, each in the order its messages were given and bounded in messages and in bytes by the table *Limits*; and send from them by priority — control, then commands, latest values, events and payload —, the highest class with something waiting first.
  - **Standard**: —
  - **Code**: —
  - **Test**: —
- **FR-003** `[pending]` — The system MUST, when a class's queue for a link has no room: replace a latest value still waiting with a newer one of the same origin and slot, counting the one replaced; let any other message wait as its name, which the neighbour asks for when it needs it (`specs/003-messages` FR-011); and close the link, naming the queue, when a control message or a name finds no room.
  - **Standard**: [NIST-800-53] SC-5 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-004** `[pending]` — The system MUST, over a link with independent streams, send its control on the link's own stream at the highest priority, writing every control message waiting for the link at once when several wait, within the bounds of a frame (`specs/003-messages` FR-009); and name on it, after a message it pushed to that neighbour as a datagram, that message too, so a datagram lost is asked for even when no other neighbour names it.
  - **Standard**: [RFC-9308] §4, §5 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-005** `[pending]` — The system MUST, over a link that gives datagrams, send each message it pushes to a neighbour (`specs/003-messages` FR-008) as a datagram that carries it whole — several messages to one datagram when they fit, taken from the queues by priority —, when it fits the largest datagram the path carries at that moment, and name it instead, as one to ask for at once, when it does not; never push a message whose body is over the body bound the neighbour declared in its hello (`specs/001-links` FR-008); and treat a pushed message already applied, or being taken in, as a copy for the origin's tree (`specs/003-messages` FR-007).
  - **Standard**: [RFC-9221] §5 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-006** `[pending]` — The system MUST ask for a body only within the budgets of the table *Limits* — the bytes being taken in from one link, and from all the links of the group —, setting aside the length its name announced when it asks, and freeing it when the body is applied, refused or its stream ends; let a body that does not fit now wait as its name, with its announcers, until the budgets have room; and never ask for, and count, a body longer than the link's whole budget or the group's body bound (`specs/003-messages` FR-020), the application told it is lost when no announcer is left.
  - **Standard**: [NIST-800-53] SC-5 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-007** `[pending]` — The system MUST answer a request for a body it keeps on a stream of its own, opened at the body's class's priority, that carries the message's signed fields and then its body, with at most the answering streams of the table *Limits* open at once on one link, the next answer waiting in its class's queue; and read a body it asked for as its bytes come, into the room set aside for it, leaving the network layer's flow control to pace the sender, so that no stream is ever left unread and a body being taken in never holds up the link's own stream nor another body.
  - **Standard**: [RFC-9000] §2.3, §4 · [RFC-9308] §4.4 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-008** `[pending]` — The system MUST stop the stream of a body it asked for, freeing its room, when the message is applied by another way meanwhile, when a newer value of the same origin and slot is named to it, or when it leaves the group; ask for a body whose stream ends before it is whole from the next announcer, freeing its room; and close the link, naming the protocol broken, when a stream answers with another message than the one asked for, carries more bytes than the body's name said, or holds fields that do not decode as a value of their type.
  - **Standard**: [RFC-9000] §3.5 · [NIST-800-53] SI-10 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-009** `[pending]` — The system MUST send as a datagram, over a link that gives them, each prune and each loss-tolerant message (`specs/003-messages` FR-014, FR-021) when it fits the largest datagram the path carries at that moment, never naming, repairing or asking for a loss-tolerant message; drop for that link, and count, a loss-tolerant message the datagram cannot carry; over a link without datagrams, send both on the link's stream, a loss-tolerant message only when the link's class of path lets it be pushed (`specs/003-messages` FR-008) and dropped and counted otherwise; and close the link, naming the protocol broken, when a datagram does not decode as a value of its type.
  - **Standard**: [RFC-9221] §5 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-010** `[pending]` — The system MUST, over a link with one stream, send its control, the messages it pushes and the bodies it is asked for on that stream as whole messages, by the same priority, each asked body after its message's signed fields; and close the link, naming the protocol broken, when its peer sends a body it was not asked for and that the link's class of path does not let be pushed, or more bytes than a body's name said — so that a link without flow control still brings no more than the member asked for.
  - **Standard**: —
  - **Code**: —
  - **Test**: —
- **FR-011** `[pending]` — The system MUST give the application, per link and per class, the counts of messages pushed as datagrams, named instead of pushed, latest values replaced and messages that waited as their names; of bodies asked for, waiting for room, never asked for — over the budget, over the body bound —, and whose streams were stopped — applied another way, replaced, the group left — or cut; and of prunes and loss-tolerant messages sent as datagrams, and of loss-tolerant messages dropped.
  - **Standard**: —
  - **Code**: —
  - **Test**: —
- **FR-012** `[pending]` — The system MUST take the bounds and budgets of the table *Limits* per group, from the group's configuration, refusing one outside its range by naming the option, the value and the range; and refuse a configuration whose budget for one link is lower than the group's body bound, or whose budget for the group is lower than its budget for one link.
  - **Standard**: —
  - **Code**: —
  - **Test**: —
- **FR-013** `[pending]` — The system MUST report every failure of this domain as a typed error of its module that says the operation — queue, push, ask, answer, take in, datagram —, the neighbour where known, the cause and the limit involved.
  - **Standard**: [NIST-800-53] SI-11 (clause not verified)
  - **Code**: —
  - **Test**: —

### Limits

The defaults, each set per group within its range (FR-012).

| Limit | Default | Range |
|---|---|---|
| Control waiting for one link | 256 messages, and 256 KiB | 16 to 65536; 16 KiB to 64 MiB |
| Commands waiting for one link | 64, and 256 KiB | 1 to 65536; 4 KiB to 1 GiB |
| Latest values waiting for one link | 256, and 256 KiB — one per origin and slot | 1 to 65536; 4 KiB to 1 GiB |
| Events waiting for one link | 256, and 256 KiB | 1 to 65536; 4 KiB to 1 GiB |
| Payload waiting for one link | 16, and 1 MiB | 1 to 65536; 4 KiB to 4 GiB |
| Streams answering requests open at once on one link | 8 | 1 to 255 |
| Bytes being taken in from one link | 1 MiB, and never less than the group's body bound | the body bound to 4 GiB |
| Bytes being taken in from all the group's links | 4 MiB, and never less than the budget for one link | that budget to 64 GiB |
| A datagram | the largest the path carries at that moment | — |

### Key Entities

- **Delivery class**: how a message waits — control, command, latest value, event or payload.
- **Slot**: what a latest value is the value of; a newer value of the same origin and slot replaces an
  older one still waiting, and stops one being taken in.
- **Queue**: what waits to go to one link in one class, in order and bounded.
- **Push**: sending a whole message unasked to a neighbour on the origin's tree — as a datagram where
  the link gives them.
- **Request**: a member's asking a neighbour for a body it was named, once its budget has room; the
  answer comes on a stream of its own.
- **Budget**: the bytes a member lets one link, and the whole group, hold while it takes bodies in.
- **Room**: the length a body's name announced, set aside in the budgets when it is asked for, until the
  body is done.
- **Loss-tolerant message**: one its sender marks so; it goes as a datagram and is never repaired.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A command published while a 4 MiB payload is crossing a simulated link of 1 Mbit/s is
  applied by the neighbour before the payload, in 100% of the runs.
- **SC-002**: A member that a hundred simulated neighbours name large bodies to at once never holds more
  bytes being taken in than its budgets, and applies every body within its bounds in the end, in 100%
  of the runs.
- **SC-003**: When two simulated neighbours name the same 1 MiB body to a member at once, one link
  carries it and the other carries none of its bytes, in 100% of the runs.
- **SC-004**: With one datagram in ten lost, every member of a settled simulated group of a thousand
  applies each of an origin's next hundred messages that are not loss-tolerant, in 100% of the runs.
- **SC-005**: Of a thousand latest values of one slot published to a neighbour across a slow simulated
  link, the neighbour applies the last, and the link carries fewer than one in ten.
- **SC-006**: A member on the reference board (Raspberry Pi 4) takes in, checks and passes on bodies of
  1 MiB over cygnus on loopback at 20 MiB/s or more.
- **SC-007**: A thousand messages of 200 bytes published at once cross a cygnus link on loopback, on the
  reference board, in fewer packets than a third of their number.

## Assumptions

- The network layer's streams, flow control and datagrams are those of the contract
  (`specs/001-links`); with cygnus, QUIC's, through cygnus's adapter, which reads a stream as its bytes
  come.
- Only messages that fit one datagram are pushed over a link that gives datagrams, and every larger body
  is asked for with its room set aside first, so no stream is ever left unread and a datagram lost costs
  one request ([RFC-9308] §4.4).
- The order of the classes is the order of sending; the order in which the application hears messages
  is the order they are applied (`specs/003-messages` FR-015), and an application that needs an
  origin's order reads it from the messages' names.
- Whether a message is loss-tolerant is its sender's to mark; egregora marks only its prunes so, for
  the tree's repair relies on its names and requests arriving.
- A member and its neighbours declare the same body bound for a group; the hello carries each one's, so
  a member never pushes a body over its neighbour's, and never asks for one over its own.

## Related Documentation

- [`docs/terminology.md`](../../docs/terminology.md) — the words this specification uses: delivery
  class, budget, check, link, body, name, push, loss-tolerant

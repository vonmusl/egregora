# Specification: Delivery

**Domain**: `004-delivery`

## Purpose and Scope

What a member sends waits and travels by its **delivery class**, and what a member takes in is held
within its **budgets**. egregora's own messages — the hello, the views, names, requests, prunes — are
its control; everything the application publishes or sends is a **command**, a **latest value**, an
**event** or **payload**. Each link has a queue per class, bounded, and sends from the highest class that
has something waiting: a command never waits behind cargo. Over a link with independent streams,
egregora's control keeps the link's own stream at the highest priority, and each body travels on a
stream of its own, at its class's priority, after a header that says what it is; a member that already
holds the body, or is taking it in from another link, stops the stream after the header, and nothing
more of it crosses the link. A member takes a body in only while its budget has room, and reserves the
body's length when the header comes: a body that does not fit now is stopped and asked for once there
is room, and one larger than the whole budget is refused at its header, before a byte of it is read; so
memory is bounded by the budgets, not by a size every message is cut to, and the network layer's flow
control makes the sender wait. What a later message repairs — a prune, a summary the application sends
to one neighbour and marks so — goes as a datagram when the link gives them and it fits what the path
carries now. A link with one stream gets the same order, which egregora keeps itself.

**In scope**: the classes, and the class of each message; the queue of each link and class, its bounds,
and what a full queue does; a latest value that replaces an older one; the order of sending; a stream
per body, its header and its priority; stopping a copy after its header; the budgets, the reservation at
a header, and a body that does not fit; datagrams, their own numbering, and what goes on the link's
stream instead; a link with one stream; the counts; the bounds and parameters of each group.

**Out of scope**: the contract, the adapter interface and the numbering of the link's stream
(`specs/001-links`); which messages exist, the tree, the window and the checks (`specs/003-messages`);
the neighbours and the reserve (`specs/002-views`); the watch's probes, which the watch's own domain
sends through this one once it is specified.

## Normative References

| ID | What it governs in this domain |
|---|---|
| `RFC-9000` | Streams with their own priorities, a stream its receiver stops reading, and flow control the receiver drives |
| `RFC-9221` | Datagrams: delivered whole or not at all, no larger than the path carries now |
| `LIT-PLUMTREE` | A copy of a body that comes again prunes its link from the origin's tree |
| `RFC-4303` | The window that numbers datagrams, by which a repeat is refused and reordering accepted |
| `NIST-800-53` | Bounds on what a peer can make a member hold, error handling |

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A command is not held up by cargo (Priority: P1)

A member publishes a large payload, then a command. On a slow link, the neighbour applies the command
first, and the payload after it; the link's own messages are never held up by either.

**Why this priority**: on a slow link a command stuck behind a large payload arrives too late to matter
(constitution, Principle VIII).

**Independent Test**: on the simulated network, with streams and a slow link, publish a 4 MiB payload
and then a command; see the neighbour apply the command before the payload, and the views' messages
and names keep flowing meanwhile; then the same over a link with one stream, where the command goes
before the payload still waiting.

**Acceptance Scenarios**:

1. **Given** a payload body on its way across a slow link with streams, **When** the member publishes
   a command, **Then** the neighbour applies the command before the payload has crossed
2. **Given** bodies of every class waiting for one link, **When** the link can take more, **Then** the
   command goes first, then the latest value, the event and the payload
3. **Given** a large body crossing a link, **When** egregora's own messages wait for that link, **Then**
   they go on the link's stream without waiting for the body

---

### User Story 2 - A member holds no more than its budget (Priority: P1)

Many neighbours push bodies to one member at once, and one pushes a body larger than everything the
member can hold. The member takes in what fits, stops what does not and asks for it later, refuses the
one too large at its header, and never holds more than its budgets.

**Why this priority**: an overlay that runs on small boards meets exhaustion first (constitution,
Principle IX); a cap on every message would limit what the application may say and still not bound
memory.

**Independent Test**: on the simulated network, have a hundred neighbours push bodies to one member,
and one push a body over the member's whole budget; see the member's bytes taken in never pass its
budgets, every body but the too large one applied in the end, the too large one stopped at its header
with nothing of it read, and the member's control messages unhindered throughout.

**Acceptance Scenarios**:

1. **Given** a member whose budget is full, **When** another body's header comes, **Then** the member
   stops that stream and asks for the body once the budget has room
2. **Given** a body longer than the member's whole budget for a link, **When** its header comes,
   **Then** the stream is stopped, nothing of the body is read, and the refusal is counted
3. **Given** a member taking in bodies to the edge of its budget, **When** a neighbour sends it a view's
   message or a name, **Then** that message is taken at once

---

### User Story 3 - A body crosses a link once, even when two push it (Priority: P1)

Two neighbours push the same body to a member at once. The member takes it from the first and stops the
second after its header; the second link carries almost nothing of it.

**Why this priority**: a body that crosses a link twice spends the link a small machine has least of
(constitution, Principle V).

**Independent Test**: on the simulated network, have two neighbours push the same large body at once;
count the bytes of it each link carried, and see the second stopped after its header and pruned from the
origin's tree.

**Acceptance Scenarios**:

1. **Given** a member taking in a body from one link, **When** the same body's header comes on another,
   **Then** that stream is stopped and the link stops pushing that origin's bodies
2. **Given** a member that already applied a message, or holds its content, **When** its body's header
   comes, **Then** the stream is stopped and nothing of the body is read
3. **Given** a link with one stream, **When** a copy already held comes, **Then** it is read and thrown
   away, and the link stops pushing that origin's bodies

---

### User Story 4 - The latest value replaces an older one (Priority: P2)

A member publishes many values of the same thing — a reading, a state — faster than a slow link takes
them. Only the latest still waiting crosses the link.

**Why this priority**: an older value of something that changed is not worth a link's time (constitution,
Principle VIII).

**Independent Test**: on the simulated network, publish a thousand latest values of one slot to a
neighbour across a slow link; see the neighbour apply the last one, the link carry a small share of
them, and the replaced ones counted.

**Acceptance Scenarios**:

1. **Given** a latest value waiting for a link, **When** the same origin publishes a newer one of the
   same slot, **Then** the newer one takes its place and the older one is counted as replaced
2. **Given** latest values of two slots waiting, **When** a newer value of one comes, **Then** the
   other is untouched

---

### User Story 5 - What a later message repairs goes as a datagram (Priority: P2)

A prune, and a summary the application sends to one neighbour and marks as one a later message
repairs, go as datagrams; one too large for the path goes on the link's stream instead. A datagram lost
changes nothing a later message does not put right.

**Why this priority**: a message a later one repairs anyway need not wait for a retransmission, nor hold
up what comes after it (constitution, Principle VIII).

**Independent Test**: on the simulated network, with datagrams lost at a rate the test sets and a path
whose largest datagram changes, have members prune and send marked summaries; see each go as a datagram
when it fits and on the stream otherwise, repeats refused, reordering accepted, and the trees still
settle.

**Acceptance Scenarios**:

1. **Given** a link that gives datagrams, **When** a member prunes it or sends a marked summary that
   fits, **Then** it goes as a datagram
2. **Given** a marked summary larger than the path carries now, or a link without datagrams, **When**
   it is sent, **Then** it goes reliably instead
3. **Given** a datagram that comes twice, **When** the second comes, **Then** it is refused and counted

---

### User Story 6 - A link with one stream keeps the same order (Priority: P3)

Over a network layer that gives one stream and no more, egregora still sends by class, takes bodies
within its budget, and drops a copy already held.

**Why this priority**: a group of machines may meet over a serial line or a radio (constitution,
Principle III); the classes must not depend on QUIC.

**Independent Test**: on the simulated network, withhold streams, flow control and datagrams; run the
stories above and see the same order, the same budgets kept, and a link that sends more than the budget
holds closed.

**Acceptance Scenarios**:

1. **Given** a link with one stream, **When** bodies of every class wait, **Then** they go by class,
   each body after its header
2. **Given** a link without flow control, **When** its peer sends more than the member's budget holds,
   **Then** the link is closed, naming the budget

### Edge Cases

- A body's stream that ends before its body is whole frees its reservation, and the body is asked for
  again from another announcer.
- A body's stream that carries more bytes than its header said, or a header that does not decode,
  closes the link, naming the protocol broken.
- A body's stream whose header does not come within the network layer's opening time is the network
  layer's to close (`specs/001-links`).
- A datagram sized for the path that the path no longer carries when it is sent goes on the stream.
- A latest value replaced after its header went out is not replaced: what is already crossing finishes.
- A body larger than the group's body bound is stopped at its header, whatever the budgets.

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
- **FR-003** `[pending]` — The system MUST, when a class's queue for a link has no room: replace a latest value still waiting with a newer one of the same origin and slot, counting the one replaced; let any other body wait as its name, which the neighbour asks for when it needs it (`specs/003-messages` FR-011); and close the link, naming the queue, when a control message or a name finds no room.
  - **Standard**: [NIST-800-53] SC-5 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-004** `[pending]` — The system MUST, over a link with independent streams, send its control on the link's stream at the highest priority, and each body on a stream of its own, opened at its class's priority, that carries the body's header — the message's name, its content name, class and slot, the body's length, and everything else the origin's signature covers or the receiver needs to check it — and then the body; with at most the body streams of the table *Limits* open at once on one link, the next body waiting in its queue.
  - **Standard**: [RFC-9000] §2.3 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-005** `[pending]` — The system MUST stop a body's stream once its header has come, reading nothing of the body, when the member already applied the message, holds its content (`specs/003-messages` FR-010), or is taking the same body in from another link; and count it as a copy for the origin's tree (`specs/003-messages` FR-007). Over a link with one stream, it reads such a copy and throws it away.
  - **Standard**: [RFC-9000] §3.5 · [LIT-PLUMTREE] (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-006** `[pending]` — The system MUST take a body in only within the budgets of the table *Limits* — the bytes being taken in from one link, and from all the links of the group —, reserving the body's length when its header comes and freeing it when the body is applied, refused, or its stream ends; stop, at its header, a body that does not fit now, keeping its name as announced by that neighbour and asking for it once the budgets have room (`specs/003-messages` FR-011); and stop, count and never ask for a body longer than the link's whole budget or the group's body bound (`specs/003-messages` FR-020), the application told it is lost when no announcer is left.
  - **Standard**: [NIST-800-53] SC-5 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-007** `[pending]` — The system MUST read a body whose length it reserved as its bytes come, leaving the network layer's flow control to pace the sender, and never leave a body's stream unread while it waits for room, so that a body waiting never holds up the link's own stream nor another body.
  - **Standard**: [RFC-9000] §4 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-008** `[pending]` — The system MUST free the reservation of a body whose stream ends before the body is whole, and ask for it from the next announcer; and close the link, naming the protocol broken, when a body's stream carries more bytes than its header said, or a header does not decode as a value of its type.
  - **Standard**: [NIST-800-53] SI-10 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-009** `[pending]` — The system MUST send as a datagram, over a link that gives them, each prune and each body the application sends to one neighbour marked as one a later message repairs, when it fits the largest datagram the path carries at that moment, and send it reliably otherwise; number its datagrams on each link with a count of their own, separate from the link's stream, and refuse and count a datagram whose count is a repeat or too far behind to be told from one, while taking datagrams that come out of order ([RFC-4303] §3.4.3); and close the link when a datagram does not decode as a value of its type.
  - **Standard**: [RFC-9221] §5 · [RFC-4303] §3.4.3 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-010** `[pending]` — The system MUST, over a link with one stream, send its control and its bodies on that stream as whole messages, by the same priority, each body after its header; read and throw away a body that does not fit its budgets now, and ask for it once they have room; and, over a link without flow control, close a link whose peer sends more than the member's budgets hold, naming the budget.
  - **Standard**: —
  - **Code**: —
  - **Test**: —
- **FR-011** `[pending]` — The system MUST give the application, per link and per class, the counts of messages sent, latest values replaced and bodies that waited as their names; of bodies stopped — as copies, for want of room, over the budget, over the body bound —; and of datagrams sent, sent reliably instead, and refused.
  - **Standard**: —
  - **Code**: —
  - **Test**: —
- **FR-012** `[pending]` — The system MUST take the bounds and budgets of the table *Limits* per group, from the group's configuration, refusing one outside its range by naming the option, the value and the range; and refuse a configuration whose budget for one link is lower than the group's body bound, or whose budget for the group is lower than its budget for one link.
  - **Standard**: —
  - **Code**: —
  - **Test**: —
- **FR-013** `[pending]` — The system MUST report every failure of this domain as a typed error of its module that says the operation — queue, open, header, take in, datagram —, the neighbour where known, the cause and the limit involved.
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
| Bodies' streams open at once on one link | 8 | 1 to 255 |
| Bytes being taken in from one link | 1 MiB, and never less than the group's body bound | the body bound to 4 GiB |
| Bytes being taken in from all the group's links | 4 MiB, and never less than the budget for one link | that budget to 64 GiB |
| Datagram counts a link's window remembers | 64 | — |
| A datagram | the largest the path carries at that moment | — |

### Key Entities

- **Delivery class**: how a message waits and goes — control, command, latest value, event or payload.
- **Slot**: what a latest value is the value of; a newer value of the same origin and slot replaces an
  older one still waiting.
- **Queue**: what waits to go to one link in one class, in order and bounded.
- **Header**: what a body's stream carries before the body — the message's name, its content name,
  class and slot, its length, and what checking it needs.
- **Budget**: the bytes a member lets one link, and the whole group, hold while it takes bodies in.
- **Reservation**: the length a body's header announces, set aside in the budgets until the body is
  done.
- **Datagram**: a message sent once, delivered whole or not at all, for what a later message repairs.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A command published while a 4 MiB payload is crossing a simulated link of 1 Mbit/s is
  applied by the neighbour before the payload, in 100% of the runs.
- **SC-002**: A member to which a hundred simulated neighbours push bodies at once never holds more
  bytes being taken in than its budgets, and applies every body within its bounds in the end, in 100%
  of the runs.
- **SC-003**: When two simulated neighbours push the same 1 MiB body at once, the second link carries
  at most one stream window of it past its header, in 100% of the runs.
- **SC-004**: With one datagram in ten lost, a settled simulated group of a thousand members still
  carries each of an origin's next hundred messages across at most one link per member that applies
  it, in 95% of those messages.
- **SC-005**: Of a thousand latest values of one slot published to a neighbour across a slow simulated
  link, the neighbour applies the last, and the link carries fewer than one in ten.
- **SC-006**: A member on the reference board (Raspberry Pi 4) takes in, checks and passes on bodies of
  1 MiB over cygnus on loopback at 20 MiB/s or more.

## Assumptions

- The network layer's streams, flow control and datagrams are those of the contract
  (`specs/001-links`); with cygnus, QUIC's, through cygnus's adapter, which cuts a body into the pieces
  its transport carries.
- Bodies pushed eagerly are small (`specs/003-messages` FR-008), and larger ones are asked for, so a
  body stopped for want of room costs a link little, and one asked for always has its reservation.
- The order of the classes is the order of sending; the order in which the application hears messages
  is the order they are applied (`specs/003-messages` FR-015), and an application that needs an
  origin's order reads it from the messages' names.
- A summary marked as one a later message repairs is the application's to mark; egregora never marks a
  published message so, for the tree's repair relies on its names and bodies arriving.
- A member and its neighbours declare the same body bound for a group; one that declares less stops
  the larger bodies at their header and counts them.

## Related Documentation

- [`docs/terminology.md`](../../docs/terminology.md) — the words this specification uses: delivery
  class, budget, check, link, body, name

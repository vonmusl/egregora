# Specification: Views

**Domain**: `002-views`

## Purpose and Scope

Every member keeps links with a small **active view** of neighbours, chosen by each other, and holds a
larger **reserve** of members it knows how to reach, from which it replaces a neighbour that fails
([LIT-HYPARVIEW]). A member joins a group through members the application names; its arrival travels
the group by random walks, so it gains neighbours and a place in reserves across the group, not only
around the member it joined through. The views change **only on events** — a join that reaches the
member, a link that opens or ends, a contact the application names —, and no periodic message
refreshes them: HyParView's shuffles have no place here. HyParView shuffles because no member knows
the whole group; in a later step the watch knows every member and which are alive, and feeds the
reserve while a neighbour is missing. What later steps carry to every member, and the watch over who is alive, run over the
active view.

**In scope**: joining through the contacts the application names; the active view, its size and its
symmetry; the reserve, its size and what feeds it; replacing a neighbour that fails; dialing again
after a failure; dialing the reserve while the active view has room; leaving; making room; the views offered as a subscription; the bounds of
what views exchange; the errors.

**Out of scope**: links, the hello and the contract (`specs/001-links`); finding contacts by a beacon
or by seed addresses, carrying a message to every member, watching who is alive, and the cost of a
path, which later domains specify.

## Normative References

| ID | What it governs in this domain |
|---|---|
| `LIT-HYPARVIEW` | The active view and the reserve, joining by random walks, neighbour requests by priority |
| `LIT-IROH-GOSSIP` | A precedent: HyParView over QUIC links, with the periodic shuffles egregora does without |
| `NIST-800-53` | Bounds on what a peer can make a member do, error handling |

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A member joins a group (Priority: P1)

A member starts with the addresses of a few members the application gives it. It joins through the
first that answers; within seconds it has a full active view and a reserve, drawn from across the
group.

**Why this priority**: a member with no neighbours hears nothing the group says.

**Independent Test**: on the simulated network, form a group of a hundred members; start one more,
given one contact; see its active view full and its reserve filled within the time of the success
criteria, with neighbours other than the contact.

**Acceptance Scenarios**:

1. **Given** contacts, **When** a member joins, **Then** it dials them in order until one accepts, and
   that one takes it as a neighbour
2. **Given** a join accepted, **When** it travels the group, **Then** other members take the joiner as
   a neighbour or into their reserve, until the joiner's active view is full
3. **Given** no contact answers, **When** every one has been tried, **Then** the application is told,
   and the member tries them again after its back-off

---

### User Story 2 - A neighbour fails, and another takes its place (Priority: P1)

A neighbour's link closes — its host died, its network broke. The member picks members from its
reserve and links to one, until its active view is full again.

**Why this priority**: a member whose neighbours die one by one ends up alone.

**Independent Test**: on the simulated network, cut a member's links to two of its neighbours; see it
fill its active view again from its reserve within the time of the success criteria.

**Acceptance Scenarios**:

1. **Given** a neighbour's link closed without a goodbye, **When** the member notices, **Then** it asks
   members of its reserve, one at a time, to become neighbours, until one accepts or the reserve is
   exhausted
2. **Given** a member whose active view is empty, **When** it asks, **Then** its request is one no
   member refuses

---

### User Story 3 - The group stays in one piece while members come and go (Priority: P1)

Members join and leave at any time. However they come and go, every member stays reachable from every
other through neighbours.

**Why this priority**: an overlay that splits under churn stops carrying messages across the split.

**Independent Test**: on the simulated network, run a thousand members; over a simulated hour, have a
fifth of them leave and as many join, at random times; sample the active views; see every member
reachable from every other through active links in every sample taken once the churn stops.

**Acceptance Scenarios**:

1. **Given** members joining and leaving at random, **When** the churn stops, **Then** within the time
   of the success criteria every member is reachable from every other through active links

---

### User Story 4 - Neighbours are mutual (Priority: P2)

Two neighbours hold each other in their active views; when one drops the other, the other learns it.

**Why this priority**: a one-way neighbour receives what it never answers for, and a message sent to
it may go nowhere.

**Independent Test**: sample the simulated group after it settles; see every active link held in
both members' active views; drop a neighbour and see the other end drop it too.

**Acceptance Scenarios**:

1. **Given** a settled group, **When** any member holds another in its active view, **Then** the other
   holds it too
2. **Given** a member that makes room by dropping a neighbour, **When** it does, **Then** the dropped
   neighbour removes it from its active view and keeps it in its reserve

---

### User Story 5 - A member that leaves says so (Priority: P2)

A member stops on purpose. It tells its neighbours, who replace it at once, and do not keep it in
their reserves.

**Why this priority**: a member that leaves without a word is mourned like a failure, and dialed
again for nothing.

**Independent Test**: on the simulated network, have a member leave; see its neighbours fill their
active views again at once, and none of them hold it in its reserve.

**Acceptance Scenarios**:

1. **Given** a member that leaves, **When** its neighbours hear it, **Then** they drop it from their
   active views and keep it out of their reserves

---

### User Story 6 - The application sees the views (Priority: P3)

The application watches its member's neighbours and reserve, to show them to a person.

**Why this priority**: a person who runs a member needs to see whom it is linked to.

**Independent Test**: subscribe to the views; see both whole first, then each change when it happens.

**Acceptance Scenarios**:

1. **Given** a subscription, **When** it starts, **Then** it gives the active view and the reserve,
   each member with its key and address, and then each change as it happens

### Edge Cases

- A group smaller than the active view: every member is every other's neighbour.
- A reserve member whose address now leads to another key: the dial's proven key does not match, so
  the entry is dropped.
- A member never takes itself, nor one of its neighbours, into its reserve.
- A join that reaches a member already holding the joiner as a neighbour is passed on; it ends there
  only when no hop is left.
- Contacts the application gives that include the member itself: that contact is skipped.
- A peer that asks for neighbours faster than a link's rate has its messages dropped
  (`specs/001-links`, FR-010).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001** `[implemented]` — The system MUST join a group through the contacts the application gives — each a key and an address —, dialing them in order until one accepts; have the contact take the joiner into its active view, answer it so, and pass the join on as random walks of the active walk's length, one fewer than its active view holds, spread over its other neighbours; have each member a walk reaches keep the joiner in its reserve when the walk is at the reserve walk's length, and pass the walk on to one of its neighbours other than the joiner, never back to it; end the walk when one hop or none is left, or at a member with no other neighbour to pass it to, that member taking the joiner into its active view — a member already holding the joiner as a neighbour passing the walk on, and ending it only when no hop is left; and, when no contact accepts, tell the application and try them again after the back-off.
  - **Standard**: [LIT-HYPARVIEW] (clause not verified)
  - **Code**: `crates/egregora/src/views.rs`
  - **Test**: `crates/egregora/src/views/tests.rs` · `crates/egregora/tests/groups.rs`
- **FR-002** `[implemented]` — The system MUST hold at most the active view's size of neighbours, each one a member that holds this member in its own active view; and, to take a new neighbour into a full active view, drop one at random, handing it a walk at its end that names the new neighbour — so that it takes the new neighbour if it has room — and telling it so that it moves this member to its reserve.
  - **Standard**: [LIT-HYPARVIEW] (clause not verified)
  - **Code**: `crates/egregora/src/views.rs`
  - **Test**: `crates/egregora/src/views/tests.rs` · `crates/egregora/tests/groups.rs`
- **FR-003** `[implemented]` — The system MUST hold at most the reserve's size of members, each a key and an address, fed by events alone — joins that reach it, links that end (a neighbour lost, a peer that refused, a neighbour that made room), the members whose low-priority requests it refused, and the contacts the application gives —; never hold the member itself or a neighbour there; drop one at random to take another into a full reserve; and drop an entry whose dial proves another key.
  - **Standard**: [LIT-HYPARVIEW] (clause not verified)
  - **Code**: `crates/egregora/src/views.rs`
  - **Test**: `crates/egregora/src/views/tests.rs`
- **FR-004** `[implemented]` — The system MUST, when a neighbour's link closes without a goodbye, ask members of its reserve chosen at random to become neighbours — first the neighbours whose links closed without a goodbye, each of which has just lost a neighbour too —, one at a time, until one accepts or none is left; asking with high priority only when its active view is empty and no other request of its own awaits an answer, and with low priority otherwise; accept a high-priority request always, and a low-priority one only when its active view has room; and take a request that gets no answer within the deadline of the table *Limits* as refused, closing its link — a peer that never answers gives no event.
  - **Standard**: [LIT-HYPARVIEW] (clause not verified)
  - **Code**: `crates/egregora/src/views.rs`
  - **Test**: `crates/egregora/src/views/tests.rs` · `crates/egregora/tests/groups.rs`
- **FR-005** `[implemented]` — The system MUST dial a member whose dial failed again only after the back-off of the table *Limits*, doubling it at each failure, and drop it from the reserve after the failures in a row the table allows.
  - **Standard**: [NIST-800-53] SC-5 (clause not verified)
  - **Code**: `crates/egregora/src/views.rs`
  - **Test**: `crates/egregora/src/views/tests.rs`
- **FR-006** `[implemented]` — The system MUST, while its active view has room, dial a member of its reserve chosen at random among those whose wait has passed (FR-005) and that no dial or link already reaches, asking it to become a neighbour (FR-004); dial no one while the active view is full; and send no periodic message, the views changing only on the events of FR-001 to FR-005 and FR-007 (maintainer, 2026-12-16).
  - **Standard**: [LIT-HYPARVIEW] (clause not verified)
  - **Code**: `crates/egregora/src/views.rs`
  - **Test**: `crates/egregora/src/views/tests.rs` · `crates/egregora/tests/groups.rs`
- **FR-007** `[implemented]` — The system MUST, when the member leaves on purpose, send each neighbour a goodbye; and, on a goodbye, drop the member that sent it from the active view, keep it out of the reserve, and fill the active view again as FR-004 does.
  - **Standard**: [LIT-HYPARVIEW] (clause not verified)
  - **Code**: `crates/egregora/src/views.rs` · `crates/egregora/src/runtime.rs`
  - **Test**: `crates/egregora/src/views/tests.rs` · `crates/egregora/tests/groups.rs` · `crates/egregora/src/runtime/tests.rs`
- **FR-008** `[implemented]` — The system MUST treat every member a join or a contact names as a hint: dial it only through the adapter, take it as a neighbour only once the network layer proved its key and its hello agreed, and keep no link open to a member that is neither a neighbour nor in the middle of a step of this domain.
  - **Standard**: [LIT-HYPARVIEW] (clause not verified)
  - **Code**: `crates/egregora/src/views.rs`
  - **Test**: `crates/egregora/src/views/tests.rs`
- **FR-009** `[implemented]` — The system MUST offer the views as a subscription that gives the active view and the reserve whole first — each member with its key and address —, and then each member taken or dropped, as it happens.
  - **Standard**: —
  - **Code**: `crates/egregora/src/core/mod.rs` · `crates/egregora/src/runtime.rs`
  - **Test**: `crates/egregora/src/runtime/tests.rs`
- **FR-010** `[implemented]` — The system MUST bound every view and every exchange by the table *Limits*, the configuration setting the sizes within their ranges, validated whole; and refuse a join that walks longer than the table allows.
  - **Standard**: [NIST-800-53] SC-5 · [NIST-800-53] SI-10 (clause not verified)
  - **Code**: `crates/egregora/src/core/mod.rs` · `crates/egregora/src/views.rs` · `crates/egregora/src/wire.rs`
  - **Test**: `crates/egregora/src/runtime/tests.rs` · `crates/egregora/src/wire/tests.rs`
- **FR-011** `[implemented]` — The system MUST report every failure of this domain as a typed error of its module that says the operation — join, take, drop, ask, dial, leave —, the member's key and address where they are known, the cause, and the limit involved.
  - **Standard**: [NIST-800-53] SI-11 (clause not verified)
  - **Code**: `crates/egregora/src/views.rs` · `crates/egregora/src/core/mod.rs`
  - **Test**: `crates/egregora/src/views/tests.rs`

### Limits

| Limit | Value |
|---|---|
| Active view | 8 members by default, configurable from 2 to 16 |
| Reserve | 32 members by default, configurable from 4 to 256 |
| The active walk's length | 6 hops |
| The reserve walk's length | 3 hops |
| Back-off before dialing a member again | 1 s, doubling up to 60 s; dropped from the reserve after 5 failures in a row |
| Contacts the application gives | 64 |
| An answer to a request to become a neighbour | 5 s |

### Key Entities

- **Active view**: the neighbours a member keeps links with, each holding it in turn.
- **Reserve**: members a member knows how to reach — a key and an address each —, to replace a
  neighbour.
- **Contact**: a member the application names, to join through.
- **Join**: a member's arrival, travelling the group by a random walk.
- **Neighbour request**: a member's ask to become a neighbour, high or low in priority.
- **Goodbye**: a member's word that it leaves.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A member joining a simulated group of a hundred holds a full active view within two
  simulated seconds, in 100% of the runs.
- **SC-002**: In a thousand simulated members, after a fifth leave and as many join, every member is
  reachable from every other through active links within thirty simulated seconds of the churn
  stopping, in 100% of the runs.
- **SC-003**: In every sample of a settled simulated group, every active link is held by both of its
  members.
- **SC-004**: A member that loses a neighbour, with live members in its reserve, holds a full active
  view again within two simulated seconds, in 100% of the runs.

## Assumptions

- Every member in a view was admitted by the network layer; a member that passes joins on as it
  chooses can bias the reserves of those it reaches, and admission is what bounds who can.
- Until the watch of a later step feeds the reserve, a member's reserve holds what joins and ended
  links left in it; a member that comes back after a long absence finds members through its contacts.
- Random choices draw from the host's randomness, and in the simulation from the seed.
- The application gives at least one contact that is a member, until the beacon and seed addresses
  of a later step find members for it.

## Related Documentation

- [`docs/terminology.md`](../../docs/terminology.md) — the words this specification uses: neighbour,
  active view, reserve, member

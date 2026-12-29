# Specification: Links

**Domain**: `001-links`

## Purpose and Scope

egregora runs over any network layer that keeps one **contract**, reached through an **adapter**. A
**link** is what the contract gives: a connection between two members that names the peer by the Ed25519
key the network layer proved, keeps what it carries secret and intact, and delivers whole messages
reliably and in order, both ways; it may also give independent streams its receiver can stop, flow
control its receiver drives, and datagrams no larger than the path carries now, which egregora uses
where they are given (`specs/004-delivery`). The adapter tells egregora's core when a link opens and
when it closes, carries its messages, and dials the addresses the core asks it to; the core does no
input or output of its own. egregora ships two adapters: cygnus's, the default, and a **simulated
network** in memory, on which every protocol of egregora is proven. A network layer that cannot keep the
contract does not carry egregora.

Every link opens with a **hello** each way: the group it is for and the versions of egregora's protocol
each end speaks. A link for another group, or with no version in common, closes. After the hello, a link
carries egregora's messages, each a value of a type egregora declares, encoded canonically and bounded
by its type.

**In scope**: the contract — what a link must give, what it may give, and what egregora does without
the latter —; the adapter interface; link events; dialing, and opaque addresses; the core, which takes
events in and gives actions out; one link per member; the hello; messages, their encoding and their
bounds; the simulated network; cygnus's adapter; several groups on one host; the errors.

**Out of scope**: whom a member keeps links with (`specs/002-views`); whether a peer may link at all,
which is the network layer's admission; carrying a message to every member (`specs/003-messages`); how
what a link carries waits and travels — the delivery classes, what is pushed and what asked for, the
budgets, datagrams — (`specs/004-delivery`); watching who is alive and finding members, which later domains specify.

## Normative References

| ID | What it governs in this domain |
|---|---|
| `LIT-MEMBERLIST` | A membership library reached through a transport interface, as egregora reaches its network layers |
| `LIT-LIBP2P` | Connections upgraded to authenticated, encrypted, multiplexed links before a protocol runs on them |
| `RFC-9000` | Independent streams within one connection, a stream its receiver stops, and flow control, which a link may give |
| `RFC-9221` | Datagrams alongside a link's streams, no larger than the path carries now, which a link may give |
| `RFC-9002` | The smoothed round-trip time a link may give |
| `LIT-CYGNUS` | The default network layer, and its admitted connections |
| `LIT-IROH` | The transport under cygnus's connections |
| `RFC-8032` | The Ed25519 key that names a link's peer |
| `RFC-8949` | The deterministic encoding of every message |
| `RFC-4303` | The anti-replay window, the model of the hop pair every message on a link carries |
| `NIST-800-53` | Bounds on what a peer can make a member do, input validation, error handling |

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Two members link over cygnus (Priority: P1)

Two hosts, members of the same cygnus network, each run egregora with cygnus's adapter. One dials the
other; the link opens, each end knows the other's key as cygnus proved it, and the hellos agree on the
group and a version.

**Why this priority**: cygnus is egregora's default network layer; a member that cannot link over it
cannot take part in a group.

**Independent Test**: start two cygnus endpoints on loopback with throwaway keys, each admitting the
other; run egregora on each with cygnus's adapter; dial one from the other; see the link open on both,
each naming the other's key, and the hellos agree.

**Acceptance Scenarios**:

1. **Given** two members admitted to one cygnus network, **When** one dials the other's address,
   **Then** a link opens on both ends, each naming the other's key
2. **Given** a link open, **When** the hellos are exchanged, **Then** both ends agree on the group and
   on the highest version both speak

---

### User Story 2 - Every protocol is proven on a simulated network (Priority: P1)

A developer runs a hundred members in memory, with links that the test opens, delays, cuts and splits
into partitions, on a clock the test drives. Two runs from the same seed are the same run.

**Why this priority**: an overlay's faults appear with many members and bad links, which no developer
can hold on a desk; a simulation that repeats exactly turns each fault found into a test.

**Independent Test**: run a hundred simulated members through the views protocol (`specs/002-views`)
twice from one seed and once from another; see the two runs from one seed give the same events, in
the same order, at the same simulated times.

**Acceptance Scenarios**:

1. **Given** a seed, **When** the same scenario runs twice, **Then** both runs give the same events at
   the same simulated times
2. **Given** a running simulation, **When** the test cuts a link or splits the members into two
   partitions, **Then** each affected link closes on both ends, with the reason

---

### User Story 3 - A link that does not keep the contract is refused (Priority: P1)

An adapter offers links that do not name the peer's key, that are not encrypted, or that do not
deliver messages reliably and in order. egregora refuses to run over it, and says what is missing.

**Why this priority**: a link that cannot say who is at the other end, or cannot keep a secret, would
carry the group to anyone.

**Independent Test**: configure the simulated network to lack each required capability in turn; see
egregora refuse it, naming the capability.

**Acceptance Scenarios**:

1. **Given** an adapter that does not declare every required capability, **When** egregora starts on
   it, **Then** it refuses, naming the capabilities missing
2. **Given** a link that opens with no peer key, **When** the adapter reports it, **Then** egregora
   closes it, naming the cause

---

### User Story 4 - A link for another group, or another version, closes (Priority: P2)

A member links to a host that runs egregora for another group, or that speaks only versions of the
protocol this member does not. The link closes, saying why.

**Why this priority**: two groups that mix are two groups that leak into each other.

**Independent Test**: on the simulated network, link two members of different groups, and two members
with no version in common; see each link close with its reason.

**Acceptance Scenarios**:

1. **Given** a hello naming another group, **When** it arrives, **Then** the link closes, naming both
   groups
2. **Given** a hello with no version in common, **When** it arrives, **Then** the link closes, naming
   the versions of each end
3. **Given** a link whose hello does not arrive within the hello's deadline, **When** the deadline
   passes, **Then** the link closes

---

### User Story 5 - Without what is optional, egregora does without (Priority: P2)

A network layer gives one stream per link, no round-trip time, no class of path and no word on the
host's interfaces. egregora runs over it all the same, and says what it does without.

**Why this priority**: small network layers give the minimum; egregora must still run on them.

**Independent Test**: run the views protocol on the simulated network with every optional capability
off; see it reach the same views as with them on.

**Acceptance Scenarios**:

1. **Given** links with one stream, **When** egregora runs over them, **Then** its messages travel on
   that stream, in the order egregora gives them
2. **Given** links with no round-trip time, **When** egregora needs one, **Then** it measures it from
   its own messages

---

### User Story 6 - A broken message ends the link (Priority: P3)

A peer sends a message over the bound of its type, or one that does not decode. The link closes, and the
member goes on with its other links.

**Why this priority**: a member that tries to parse what does not decode, or to hold what does not
fit, is a member a peer can crash.

**Independent Test**: from a simulated peer, send a message over the bound and one with broken bytes;
see each link close, naming the cause, and the other links unaffected.

**Acceptance Scenarios**:

1. **Given** a message over the bound of every type its stream may carry, **When** it arrives, **Then**
   the link closes before the message is decoded; and one over its own type's bound, once its type is
   read
2. **Given** a message that does not decode as a value of its type, **When** it arrives, **Then** the
   link closes, naming the type

### Edge Cases

- Two members that dial each other at once open two links: the one the greater key dialed stays, and
  the other closes as a duplicate.
- A link whose peer key is the member's own closes.
- An address the adapter cannot read fails its dial at once, naming the adapter.
- An adapter that stops closes every link it held, with the reason.
- One host in two groups runs one core per group; a link belongs to one group, and never carries
  another's messages.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001** `[implemented]` — The system MUST keep its core free of input and output: take link events, messages and the time in, and give messages to send, dials, link closes and timers out; reaching a network only through an adapter.
  - **Standard**: —
  - **Code**: `crates/egregora/src/core/mod.rs` · `crates/egregora/src/core/router.rs`
  - **Test**: `crates/egregora/src/sim/tests.rs` · `crates/egregora/tests/groups.rs`
- **FR-002** `[implemented]` — The system MUST refuse to run over an adapter that does not declare every capability the table *The contract* requires, naming the capabilities missing; and close a link that opens without naming its peer's key.
  - **Standard**: [LIT-MEMBERLIST] · [LIT-LIBP2P] (clause not verified)
  - **Code**: `crates/egregora/src/contract.rs` · `crates/egregora/src/core/router.rs` · `crates/egregora/src/runtime.rs`
  - **Test**: `crates/egregora/src/sim/tests.rs` · `crates/egregora/src/runtime/tests.rs` · `crates/egregora/src/core/links/tests.rs`
- **FR-003** `[pending]` — The system MUST use each optional capability of the table *The contract* where an adapter declares it, and do what the table says without it.
  - **Standard**: [RFC-9000] §2 · [RFC-9002] §5 (clause not verified)
  - **Code**: `crates/egregora/src/core/links.rs` · `crates/egregora/src/views.rs` · `crates/egregora/src/sim/mod.rs`
  - **Test**: `crates/egregora/tests/groups.rs` · `crates/egregora/src/views/tests.rs`
- **FR-004** `[pending]` — The system MUST reach a network layer only through an adapter interface it declares, by which an adapter declares its capabilities, dials an address, closes a link, sends a message on a link, and reports a link opened — with its peer's key and address —, a message received, a link closed — with its reason —, and, when it declares them, a round-trip time, a class of path and the state of the host's interfaces; and, when it declares them, by which it opens a stream at a priority and writes to it as its bytes are ready, stops a stream it receives, reports a stream opened, its bytes as they come and its end, sends datagrams — several at once —, reports those received, and says the largest datagram a link's path carries at that moment.
  - **Standard**: [LIT-MEMBERLIST] (clause not verified)
  - **Code**: `crates/egregora/src/contract.rs` · `crates/egregora/src/runtime.rs`
  - **Test**: `crates/egregora/src/runtime/tests.rs`
- **FR-005** `[implemented]` — The system MUST treat an address as bytes the adapter wrote, at most the size of the table *Limits*: keep it and pass it along with the key it reaches, and never read inside it.
  - **Standard**: —
  - **Code**: `crates/egregora/src/contract.rs`
  - **Test**: `crates/egregora/src/contract.rs`
- **FR-006** `[implemented]` — The system MUST open no link but through its adapter, leaving whether a peer may link at all to the network layer's admission.
  - **Standard**: [LIT-CYGNUS] (clause not verified)
  - **Code**: `crates/egregora/src/core/router.rs`
  - **Test**: `crates/egregora/src/sim/tests.rs` · `crates/egregora/tests/groups.rs`
- **FR-007** `[implemented]` — The system MUST keep one link per member: when a second link to the same member opens, keep the one the greater key dialed and close the other as a duplicate — and, when that member dialed both, keep the newer, for a member dials no one it already reaches, so the older is a link it no longer holds —; and close a link whose peer key is the member's own.
  - **Standard**: —
  - **Code**: `crates/egregora/src/core/links.rs`
  - **Test**: `crates/egregora/src/core/links/tests.rs`
- **FR-008** `[pending]` — The system MUST send, as the first message each way on every link, a hello that names the group's 32-byte identifier, the protocol versions the member speaks and the body bound it declared for the group (`specs/003-messages` FR-020); use the highest version both speak; and close a link whose hello names another group, shares no version, or does not arrive within the hello's deadline — the one timer of this domain, for a peer that never speaks gives no event —, naming the cause.
  - **Standard**: —
  - **Code**: `crates/egregora/src/core/links.rs` · `crates/egregora/src/core/router.rs`
  - **Test**: `crates/egregora/src/core/links/tests.rs`
- **FR-009** `[implemented]` — The system MUST send only messages that are values of the types it declares, each with its version, in the deterministic encoding of RFC 8949; and close a link that sends a message that does not decode as a value of its type, naming the type.
  - **Standard**: [RFC-8949] §4.2 · [NIST-800-53] SI-10 (clause not verified)
  - **Code**: `crates/egregora/src/wire.rs` · `crates/egregora/src/core/links.rs`
  - **Test**: `crates/egregora/src/wire/tests.rs` · `crates/egregora/src/core/links/tests.rs`
- **FR-010** `[pending]` — The system MUST bound what a link can make a member do by the table *Limits*: close a link that sends a message longer than every type its stream may carry allows, before decoding it, and one longer than its own type allows, once its type is read — each type bounded by its fields, and a body by the group's body bound (`specs/003-messages` FR-020) —; drop, and count, the messages of the views (`specs/002-views`) a link sends above their rate — the messages of `specs/003-messages`, which every link carries for the whole group, bounded by that domain's own limits instead —; and close, and count, a link that opens while its group holds the most links the table allows.
  - **Standard**: [NIST-800-53] SC-5 (clause not verified)
  - **Code**: `crates/egregora/src/core/links.rs`
  - **Test**: `crates/egregora/src/core/links/tests.rs` · `crates/egregora/src/core/tests.rs`
- **FR-011** `[pending]` — The system MUST offer a simulated network: an adapter in memory that keeps the contract, holds any number of members, lets a test open, delay and cut links and split members into partitions, declares or withholds each optional capability, runs on a clock the test drives, and gives the same run from the same seed; and that models, when it declares them, independent streams with their priorities, a stream its receiver stops, flow-control windows per stream and per link that make a sender wait, links of a bandwidth the test sets, and datagrams lost, reordered or too large for a path whose largest datagram changes, at rates the test sets.
  - **Standard**: —
  - **Code**: `crates/egregora/src/sim/mod.rs`
  - **Test**: `crates/egregora/src/sim/tests.rs` · `crates/egregora/tests/groups.rs`
- **FR-012** `[pending]` — The system MUST offer cygnus's adapter: links on cygnus connections, each admitted by cygnus, under the protocol name the application gives — cygnus's members' protocol when it gives none —, naming the peer by the key cygnus proved; addresses that are cygnus's means of dialing a key; the round-trip time and the class of path cygnus gives; each stream on a cygnus stream of its own, at its priority, written and read as its bytes come, and stopped as the core asks; cygnus's flow control; datagrams sent and read several at once, sized by the largest cygnus's connection carries at that moment, a full buffer making the sender wait instead of dropping one; and what waits to be sent on a link's stream bounded by the table *Limits*, a send past the bound refused.
  - **Standard**: [LIT-CYGNUS] · [LIT-IROH] (clause not verified)
  - **Code**: `crates/egregora/src/cygnus/mod.rs` · `crates/egregora/src/cygnus/address.rs`
  - **Test**: `crates/egregora/src/cygnus/tests.rs` · `crates/egregora/src/cygnus/address.rs`
- **FR-013** `[implemented]` — The system MUST run each group a member belongs to as its own core, under its own identifier, a link belonging to one group and carrying no other group's messages.
  - **Standard**: —
  - **Code**: `crates/egregora/src/core/router.rs` · `crates/egregora/src/runtime.rs`
  - **Test**: `crates/egregora/tests/groups.rs` · `crates/egregora/src/runtime/tests.rs`
- **FR-014** `[implemented]` — The system MUST report every failure of this domain as a typed error of its module that says the operation — start, dial, open, hello, send, receive —, the peer's key and address where they are known, the cause, and the limit involved.
  - **Standard**: [NIST-800-53] SI-11 (clause not verified)
  - **Code**: `crates/egregora/src/contract.rs` · `crates/egregora/src/core/mod.rs` · `crates/egregora/src/wire.rs`
  - **Test**: `crates/egregora/src/core/links/tests.rs` · `crates/egregora/src/views/tests.rs`
- **FR-015** `[pending]` — The system MUST number every message a member sends on a link's stream after the hello — the streams that answer requests and the datagrams carrying none, for a repeat of either changes nothing (`specs/003-messages` FR-006) — with its hop pair — the member's incarnation, and a count that is one for the whole host, starts at 1 at each start and grows by one with every message —, and close the link, naming the protocol broken, when a message's pair has a zero, an incarnation lower than the greatest the receiver saw from that member on any link, or a count not greater than the last at the same incarnation on that link; remembering the greatest incarnation of at most the members of the table *Limits* ([RFC-4303] §3.4.3).
  - **Standard**: [RFC-4303] §3.4.3 (clause not verified)
  - **Code**: `crates/egregora/src/core/links.rs` · `crates/egregora/src/core/router.rs` · `crates/egregora/src/wire.rs`
  - **Test**: `crates/egregora/src/core/tests.rs` · `crates/egregora/src/wire/tests.rs`
- **FR-016** `[pending]` — The system MUST let a network layer refuse a message because a link can take no more, without closing the link, and say once when it can take more; keep what then waits for that link in its queues, by class and within their bounds (`specs/004-delivery` FR-002, FR-003); hand it over when the link can take more; and close, naming why, a link that leaves more waiting than the bounds.
  - **Standard**: [NIST-800-53] SC-5 (clause not verified)
  - **Code**: `crates/egregora/src/core/links.rs` · `crates/egregora/src/contract.rs` · `crates/egregora/src/runtime.rs` · `crates/egregora/src/cygnus/mod.rs`
  - **Test**: `crates/egregora/src/core/tests.rs` · `crates/egregora/src/cygnus/tests.rs`

### The contract

| Capability | Required | What egregora does without it |
|---|---|---|
| The peer named by the Ed25519 key the network layer proved | yes | — |
| Confidentiality and integrity of everything the link carries | yes | — |
| Whole messages, delivered reliably and in order, both ways | yes | — |
| An event when a link opens, and when it closes with its reason | yes | — |
| Dialing an address the adapter wrote | yes | — |
| Independent streams, each opened at its priority and read as its bytes come, which the receiving end can stop | no | sends every message on one stream, in the order of `specs/004-delivery`, an asked body after its message's signed fields |
| Flow control the receiving end drives | no | closes a link whose peer sends a body it was not asked for, or more than the body's name said (`specs/004-delivery` FR-010) |
| Unreliable datagrams, with the largest the path carries at that moment | no | pushes messages, and sends prunes and loss-tolerant messages, on the link's stream (`specs/004-delivery` FR-009) |
| Saying when a link that refused a message for being full can take more | no — yes for a layer that refuses for it | — |
| A smoothed round-trip time per link | no | measures one from its own messages |
| The class of a path — direct or relayed | no | gives every path the same cost |
| The state of the host's network interfaces | no | does not freeze its watch when the host loses every interface, and says so |

### Limits

| Limit | Value |
|---|---|
| A message on a link | the bound of its type, from the bounds of its fields; a body's, the group's body bound (`specs/003-messages`) |
| Messages of the views a link may send | 64 per second, in bursts of up to 64; the rest dropped and counted |
| The hello's deadline | 5 s |
| An address | 256 bytes |
| Links a group holds at once | 64 |
| Versions named in a hello | 8 |
| What waits to be sent on a link's stream of cygnus's adapter | 64 messages and 256 KiB, those being sent included |
| Members whose greatest incarnation a member remembers | 8192 |

### Key Entities

- **Link**: a connection to another member that keeps the contract, in one group.
- **Adapter**: what fits a network layer to the contract; cygnus's and the simulated network's are
  shipped.
- **Capability**: something a link gives, required or optional.
- **Address**: bytes an adapter wrote, by which it dials a member.
- **Hello**: the first message each way: the group and the versions.
- **Group**: the members one egregora joins together, under a 32-byte identifier.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Two members on loopback over cygnus open a link and agree on their hellos in under 200 ms
  on a small board.
- **SC-002**: Two simulated runs from the same seed give the same events at the same simulated times,
  in 100% of the tests.
- **SC-003**: Every adapter or link the tests make lack a required capability is refused, naming it,
  in 100% of the tests.
- **SC-004**: A thousand simulated members run the views protocol for ten simulated minutes in under
  one minute on a small board.
- **SC-005**: Every oversized or broken message in the tests closes its link and no other, in 100% of
  the tests.

## Assumptions

- The network layer proves the peer's key and encrypts the link; egregora takes the key it reports as
  proven. With cygnus, admission by its chains and rules decides who may link.
- cygnus's adapter needs a cygnus endpoint that serves the protocol name the application gives (cygnus's
  specifications 004 and 007).
- A path's class is direct or relayed, and no more, as iroh classes a path: an IP path or a relay
  ([LIT-IROH]). A path inside one local network is not told apart from a direct one across the
  internet: iroh prefers every direct path to a relay, and among direct paths the lowest round-trip
  time, so a local path wins by its time alone; a guess from the address would mislead as often as it
  helped; and an application that wants its traffic kept on its local network runs a group confined to
  it (the maintainer, 2026-12-26).
- A network layer that cannot give the required capabilities — plain datagrams alone among them — does
  not carry egregora's links; egregora's own beacon, which travels outside a link, is a later domain's.

## Related Documentation

- [`docs/terminology.md`](../../docs/terminology.md) — the words this specification uses: link, adapter,
  contract, group, member

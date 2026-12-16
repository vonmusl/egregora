# Data Model: Links and Views

**Plan**: [plan.md](plan.md) · **Specifications**: [001-links](../../spec.md),
[002-views](../../../002-views/spec.md)

Names are the Rust types the plan introduces; sizes and bounds are the specifications'.

---

## Identities and addresses (`contract`)

| Type | Holds | Bound |
|---|---|---|
| `MemberKey([u8; 32])` | an Ed25519 public key, as the network layer proved it | 32 bytes |
| `GroupId([u8; 32])` | the group's identifier, given by the application | 32 bytes |
| `Address(Vec<u8>)` | bytes the adapter wrote; never read by egregora | 256 bytes |
| `Member { key, address }` | how to reach a member | — |
| `LinkId(u64)` | the driver's or the simulation's name for one link | — |

## Capabilities (`contract::Capabilities`)

Required, each a `bool` that must be true: `proven_peer`, `confidential`, `reliable_ordered`,
`link_events`, `dial`. Optional: `streams`, `rtt`, `path_class`, `interfaces`. An adapter declares
them once; the driver refuses one that lacks a required capability, naming each (001 FR-002).

## Link events and actions (`contract`)

| In (`LinkEvent`) | Out (`Action`) |
|---|---|
| `Opened { link, peer: Option<MemberKey>, address, dialed: bool }` | `Dial(Address)` |
| `Message { link, bytes }` | `Send { link, bytes }` |
| `Closed { link, reason: CloseReason }` | `Close { link, reason: CloseReason }` |
| `DialFailed { address, cause }` | `Timer { at: u64, what: TimerKind }` |
| `Rtt { link, ms }`, `Path { link, class }`, `Interfaces { up }` (optional) | `Event { group, event: GroupEvent }` |

`CloseReason`: `Duplicate`, `OwnKey`, `NoPeerKey`, `OtherGroup { theirs }`, `NoCommonVersion { ours,
theirs }`, `HelloDeadline { limit_ms }`, `NoAnswer { limit_ms }`, `TooManyLinks { limit }`, `TooLarge {
size, limit }`, `Malformed { error: wire::Error }`, `Refused` (a neighbour request refused),
`Unneeded` (a link no step needs any more), `Disconnected`, `Goodbye`, `AdapterStopped`,
`Network(String)`.

A link another member opened belongs to no group until its hello names one: it waits in the host's
lobby (`core::Router`), at most 64 links and 5 s each. A link this member dialed belongs to the group
that asked for the dial.

## A link, in the core (`core::links`)

```text
opened ──hello sent──▶ awaiting hello ──hello agrees──▶ open ──closed──▶ gone
                          │                                │
                          ├─ other group / no version ─────┤
                          ├─ hello deadline (5 s) ─────────┤
                          └─ too large / malformed ────────┘
```

Per link: its peer, who dialed, the agreed version, a token bucket (64 tokens, 64 per second, refilled
from the time each message brings), the count of messages dropped above the rate.

**One link per member** (001 FR-007): a second open link to the same key keeps the one the greater key
dialed, and closes the other as `Duplicate`; when the same member dialed both, the newer stays.

**Links a group holds**: at most 64; one more is closed as `TooManyLinks` and counted.

**The adapter's events**: a bounded channel of 128; a full one makes the adapter wait.

## Views (`views`)

| Field | Type | Bound |
|---|---|---|
| `active` | members holding this member in turn | 8 by default, 2–16 |
| `reserve` | members to dial, each with its wait and failures in a row | 32 by default, 4–256 |
| `asking_high` | whether a high-priority request awaits an answer | — |

Reserve entry: `{ member, wait: 1 s doubling to 60 s, failures: 0–5, due: u64 }`. The reserve never
holds the member itself or a neighbour. A full reserve drops one at random for a new one.

**A join** (002 FR-001, FR-002; [contracts/wire.md](contracts/wire.md)): the contact answers the
joiner's `Join` with `NeighbourAnswer { accepted: true }`, then sends `active − 1` `ForwardJoin`s of 6
hops over its other neighbours, in turn; the member where a walk ends (1 hop or none left, or no other
neighbour) dials the joiner and asks `Neighbour { low }`, the joiner accepting while it has room. A
neighbour dropped to make room gets a `ForwardJoin` of 0 hops naming the new neighbour, then
`Disconnect`.

**Events that change the views**: a join that reaches the member; a link that opens with a neighbour
request; a link that closes (a neighbour lost, a refusal, a neighbour that made room); a dial that
fails; a contact the application gives; a goodbye. No timer changes them, but the wait of a reserve
entry, which makes it dialable again.

## Group events (`core::GroupEvent`), for the subscription

`Views { active, reserve }` (first, whole), `NeighbourTaken(Member)`, `NeighbourDropped { member, why
}`, `ReserveTaken(Member)`, `ReserveDropped { member, why }`, `NoContactAnswered { contacts,
retry_in_ms }`, `LinkRefused { peer, address, reason }` (a link a group dialed that closed before its
hello agreed), `Failed(views::Error)` (an operation of 002 FR-011 that failed).

## Configuration (`core::Config`)

`group: GroupId`; `active: u8` (2–16, default 8); `reserve: u16` (4–256, default 32); `contacts:
Vec<Member>` (at most 64). Validated whole before a group starts, naming the first option out of its
range (002 FR-010).

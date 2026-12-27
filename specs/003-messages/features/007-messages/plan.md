# Implementation Plan: Messages

**Branch**: `feature/007-messages` | **Specification**: [spec.md](../../spec.md)

**Input**: the domain `specs/003-messages`, new in step 0.2 (FR-001 to FR-018), with three
requirements of `specs/001-links` it brings (FR-010, FR-015, FR-016); the 21 rows of
`specs/deviations.md` are this plan's own. The path is the one for a new feature: specify, clarify,
plan, tasks, analyze, implement, converge.

## Summary

A member publishes a message once, and every member applies it once. The message is signed by its
origin with Ed25519 (ed25519-dalek, strict), named by origin, incarnation and sequence, checked against
a window per origin, the signature and the application's judge — before anything acts on it or passes
it on —, and carried along a tree of its origin: bodies eagerly where they are small and the path
direct, names elsewhere, framed at the end of each turn of the core. A missing body is asked for when
the event that dooms it comes — the link closed, no eager neighbour left — and else at a deadline drawn
from the round-trip time, the one timer. A content published by several members is carried once. A
body can go to one neighbour alone. Every message on a link carries the sender's hop pair; a link that
can take no more keeps what waits for it, bounded, instead of closing. The wire becomes version 2.

## Questionnaire of design decisions

Each question is answered first from the designs the maintainer pointed to and from egregora's
principles; what they left open was put to the maintainer on 2026-12-27, before any code.

| # | Question | Answer | From |
|---|---|---|---|
| 1 | Is every message signed by its origin, or only the content inside it? | **The origin signs the message**, over its name, its group and its body (maintainer) | R3 |
| 2 | How does the judge learn who an origin is? | **A credential, carried once per link**, with the key (maintainer) | R5, R6 |
| 3 | Does egregora declare an ordering interface, with a time-based option? | **No**: names are incarnation and sequence; time-based order stays merkv's (maintainer) | R2 |
| 4 | Is a body to one neighbour signed? | **No**: its link proves the sender; constitution 2.0.0, IV (maintainer) | R14 |
| 5 | Does the hop pair carry the sender's time? | **No**, for now (maintainer) | R7 |
| 6 | Does the rate of a link limit every message? | **The views' alone** (maintainer) | R8 |
| 7 | Which encoding, and does version 1 stay? | **egregora's CBOR subset; version 2 alone** (maintainer) | R8 |
| 8 | What goes eagerly on a direct path, and on a relayed one? | **Under 16 KiB; nothing**, both per group (maintainer) | R10 |
| 9 | Which Ed25519 implementation? | **ed25519-dalek, strict**, as merkv and cygnus (maintainer, constitution 2.0.0, XI) | R3 |
| 10 | Is a body kept by a timer? | **No**: trimmed on events (maintainer, Q6) | R11 |
| 11 | What happens when a link's queue is full? | The link stays open; egregora keeps what waits, bounded, and the network layer says when it can take more | R12 |
| 12 | How many bodies are asked of one neighbour at once? | **32 in flight**, the rest asked as requests end; found while implementing, to put to the maintainer in the pull request | R19 |

## Technical Context

**Crates affected**: `egregora` — the module `messages/` (new), `wire.rs` (version 2), `core/` (the
group's messages, the hop pair, the lanes, the timer), `contract.rs` (`SendError::full`,
`LinkEvent::Ready`), `runtime.rs` (the signer, the judge, the calls), `sim/` (keys, signers, judges),
`cygnus/` (full and ready), its manifest.

**New dependencies**: `ed25519-dalek` 3, no default feature, as a direct dependency — already in the
lock through `cygnus-core`, so no package is added ([R3](research.md)).

**Wire and disk formats**: egregora's protocol, version 2 ([contracts/wire.md](contracts/wire.md));
version 1 leaves. Nothing is stored.

**Cryptography**: Ed25519 signatures checked with ed25519-dalek's strict verification; signing is the
application's signer's. No cipher.

**Hosts and networks**: the simulated network for every scenario; two cygnus endpoints on loopback for
the adapter's full and ready; the build image with no route out.

**Tests**: the window, the signed encoding and the tree alone (`messages/*/tests.rs`); the wire's
vectors; the core's group with its messages; the scenarios SC-001 to SC-004 and the user stories in
`tests/groups.rs` over the simulated network; the adapter's burst over cygnus; SC-005 timed.

**Performance goals**: SC-001 to SC-004 in simulated time; SC-005 a thousand messages of 1 KiB a
second through one member on the reference board.

**Constraints**: one timer per group, where no event exists; every table bounded by the group's limits;
the judge asked once per origin and change; nothing copied per subscriber.

## Standards Consulted

`EGREGORA_STANDARDS_DIR` is not set on this machine: no clause below was checked against its text.

| ID | Clauses | Text checked | What it decides in this plan |
|---|---|---|---|
| `LIT-PLUMTREE` | §3 (eager and lazy push, prune, graft), §4 (repair) | no — clause not verified | The tree of each origin, the names, the repair |
| `RFC-4303` | §3.4.3 | no — clause not verified | The window of each origin |
| `RFC-8032` | §5.1.6, §5.1.7 | no — clause not verified | The signature and its strict check |
| `RFC-8949` | §4.2.1 | no — clause not verified | The encoding of version 2 and of the signed bytes |
| `LIT-ED25519-DALEK` | its verification API | yes — the 3.0.0 documentation, read on 2026-12-27 | `verify_strict`, a key decompressed once |
| `NIST-800-53` | SC-5 | no — clause not verified | Every table and lane bounded |

## Philosophy and Goals

This step serves **G1** (said once, heard by every member) through **T1** and **T4**: a message a
member publishes once reaches every member its links reach, applied once; **G3** (only members are
heard) through **T2** and **T3**: every message is checked — its signature and its origin — before any
member acts on it or passes it on; and **G5** (any network, any machine) through **T6** and **T7**:
bounds and budgets per group, one timer, and bodies that cross a relayed path only when asked for.

## Constitution Check

*Before Phase 0, and again after Phase 1: both pass.*

| Principle or rule | Verdict |
|---|---|
| I The overlay, only; rules 4, 8 | pass — egregora signs with the application's signer and stores nothing; the core reads no clock and opens nothing |
| II Fail closed | pass — a broken hop pair, a bad signature, a refused origin, a frame over its bounds, a stuck link: each refuses or closes, counted |
| III Any network layer, one contract; rule 6 | pass — the contract gains an optional capability (saying when a full link takes more), required only of a layer that refuses for it |
| IV Only members are heard; rule 5 | pass — every message beyond its link checked and judged before it is relayed or delivered; a body to one neighbour proven by its link (2.0.0) |
| V Said once, heard by all | pass — a tree per origin, eager and lazy, repair on events and at the safety deadline, the cheaper path first |
| VI–VIII | not touched |
| IX Bounded; rule 7 | pass — every table of the data model bounded by the group's limits; the lanes by 001's |
| X Sovereign; rule 27 | pass — nothing dials but the views; messages travel between neighbours only |
| XI Audited cryptography; rules 1–3 | pass — Ed25519 only, ed25519-dalek, the maintainer's choice; no other primitive |
| XII Opaque library | pass — no third-party type in a signature; the signer and the judge are egregora's traits |
| XIII Explicit errors | pass — every refusal typed, naming the operation, the origin or neighbour, the cause and the limit |
| XIV Distrust of packages | pass — one direct dependency, already in the lock |
| XV Standards complied with; rule 19 | pass, with every clause not read marked |
| XVI Event-driven | pass — repair on events; one timer per group, re-armed only when its earliest deadline moves earlier; kept bodies trimmed on events |
| XVII Ready for a microcontroller | pass — `messages/` is pure logic, no clock, no I/O; ed25519-dalek builds without `std` |
| XVIII Zero-cost abstractions | pass — the signer static; the judge dynamic, asked once per origin and change; bodies shared, never copied per subscriber |
| Rules 9–13 (code shape) | pass by review, at every task |
| Rules 16, 25, 26 (tests and builds) | pass — throwaway keys from a seed, the build image unchanged, incremental builds, no route out |

## Open Specification Deviations

*GATE: passes — every row of `specs/deviations.md` is this plan's own.*

| Specification | Requirement | What the code does today | Does this plan fix it? |
|---|---|---|---|
| `specs/001-links/spec.md` | FR-010 | every message counts against a link's rate | yes |
| `specs/001-links/spec.md` | FR-015 | no hop pair | yes |
| `specs/001-links/spec.md` | FR-016 | a refused message closes its link | yes |
| `specs/003-messages/spec.md` | FR-001 to FR-018 | no messages | yes |

## Standards Deviations Found

None.

## Impact on the Living Specification

| Specification | Requirement | Change |
|---|---|---|
| `specs/001-links/spec.md` | FR-010, FR-015, FR-016 | `[pending]` → `[implemented]`; their rows leave `specs/deviations.md` |
| `specs/001-links/spec.md` | FR-008, FR-009 | the hello names version 2; version 1 leaves |
| `specs/003-messages/spec.md` | FR-001 to FR-018 | `[pending]` → `[implemented]`; their rows leave |
| `specs/003-messages/spec.md` | SC-001 to SC-005 | measured, the measures in the PR |
| `docs/` | `wire.md`, `core.md`, `runtime.md`, `contract.md`, `sim.md`, `cygnus.md`, new `messages.md` | version 2, the messages, the lane, the new calls |

## Project Structure

### Documents of this feature

```text
specs/003-messages/
├── spec.md
├── plan.md              # This file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── wire.md          # The protocol, version 2
│   └── api.md           # What changes in the public interface
├── tasks.md             # Phase 2 (/speckit-tasks)
└── features/007-messages/   # where the seven above move when the work closes
```

### Source code

```text
Cargo.toml                                   # ed25519-dalek's crates built optimised in every profile
crates/egregora/Cargo.toml                   # ed25519-dalek
crates/egregora/src/lib.rs                   # the module, its exports
crates/egregora/src/contract.rs              # SendError::full, LinkEvent::Ready, TimerKind::Spread
crates/egregora/src/wire.rs                  # version 2: the hop pair, types 7 to 13
crates/egregora/src/messages/mod.rs          # new: a group's messages
crates/egregora/src/messages/window.rs       # new: the window of each origin
crates/egregora/src/messages/signed.rs       # new: the signed encoding, the check, the signer and the judge
crates/egregora/src/messages/tree.rs         # new: the tree of each origin, the waits, the bodies kept
crates/egregora/src/messages/limits.rs       # new: the limits of a group
crates/egregora/src/core/mod.rs              # the group's messages, its timer, its events
crates/egregora/src/core/links.rs            # the hop pair, the views' rate, the lanes
crates/egregora/src/core/router.rs           # the hop count, the incarnations heard, publish, send, judge again
crates/egregora/src/runtime.rs               # the signer, the judge, the new calls
crates/egregora/src/sim/mod.rs               # keys, signers, judges, publish
crates/egregora/src/cygnus/mod.rs            # full and ready
crates/egregora/tests/groups.rs              # the scenarios
tests/contracts/cargo-deps.sh                # ed25519-dalek on the closed list
docs/messages.md                             # new
docs/wire.md, docs/core.md, docs/runtime.md, docs/contract.md, docs/sim.md, docs/cygnus.md,
docs/organization.md, README.md, crates/egregora/README.md
```

**Structure decision**: the messages are one module, pure, one state machine per group beside the
views; the tree, the window and the signed encoding are files of their own, each tested alone.

## Complexity Tracking

None.

# Implementation Plan: cygnus's adapter

**Branch**: `feature/005-cygnus-adapter` | **Specification**: [spec.md](../../spec.md)

**Input**: the one `[pending]` requirement of `specs/001-links` — FR-012, cygnus's adapter — with
User Story 1 and SC-001, which wait on it; it closes the one row of `specs/deviations.md`. The path is
the one for closing a deviation: plan, tasks, analyze, implement, converge.

## Summary

`cygnus-core` 0.2 is on crates.io (2026-12-27), so egregora's first adapter can be built where the
constitution puts it: in egregora, behind the feature `cygnus`. Each link is a cygnus connection of its
own, admitted by cygnus, under the members' protocol unless the application names the endpoint's own;
a link carries one stream. An address is a key and the locators it is reached at, and a dial prefers
the record cygnus's members' table holds for the key. The round-trip time and the class of the path —
direct or relayed, as iroh classes a path — are reported on events, never on a timer. The tests run two
endpoints on loopback, on `cygnus-aws-lc`, the AWS-LC backend cygnus publishes for that — and for any
application that wants it —, as a development dependency alone.

## Questionnaire of design decisions

Each question is answered first from the designs the maintainer pointed to and from cygnus's
principles; what they left open was put to the maintainer on 2026-12-26, before any code.

| # | Question | Answer | From |
|---|---|---|---|
| 1 | Which crypto backend do egregora's tests run cygnus on, now that `cygnus-core` ships none? | **`cygnus-aws-lc`**, a crate cygnus publishes first, implementing `cygnus-core`'s backend interface; a development dependency alone (maintainer; first a copy, then this) | R10 |
| 2 | Is a link a cygnus connection, or a stream of a connection shared by every link to one peer? | **A connection per link** (maintainer) | R1 |
| 3 | How is a local path told from a direct one? | **It is not**: a path is direct or relayed, as iroh classes it; the lowest round-trip time wins among direct paths (maintainer, inspired by iroh) | R9 |
| 4 | When do the principles of 2026-12-17 — ready for a microcontroller, zero-cost abstractions — land? | **Now**, as constitution 1.2.0, first on this branch; the ordering interface waits for 0.2 (maintainer) | R13 |
| 5 | Which protocol do the links run under? | The members' protocol, or the endpoint's own when the application says so (FR-012) | R2 |
| 6 | What is an address? | Version 1: the key, then the locators; a dial prefers the members' table's record | R3 |
| 7 | When are the round-trip time and the path reported? | At the opening, at each path change cygnus publishes, and with each message received, past 5 ms | R8 |

## Technical Context

**Crates affected**: `egregora` — the module `cygnus/` (new), `contract.rs` (`PathClass` loses
`Local`), `sim/` (no local paths), its manifest.

**New dependencies**: `cygnus-core` 0.2 (feature `cygnus`, no default feature); for the tests alone,
`cygnus-aws-lc` — each with its reason in [R10](research.md) and [R11](research.md). The tasks wait for
`cygnus-aws-lc` on crates.io.

**Wire and disk formats**: the adapter's address, version 1 ([contracts/cygnus.md](contracts/cygnus.md)),
carried inside egregora's own messages (joins) between members; nothing older exists. egregora's
protocol is unchanged. Nothing is stored.

**Cryptography**: none in egregora's library code. The application's cygnus backend proves each key and
encrypts each link. The tests' backend is AWS-LC (FIPS 140-3 validated; its ML-KEM formally verified),
in test code alone.

**Hosts and networks**: two endpoints on loopback, in the build image with no route out; no relay.

**Tests**: the adapter's unit tests in `crates/egregora/src/cygnus/tests.rs` — two endpoints, the link,
the hellos, closing, the address format, the round-trip time and path —; the contracts `cargo-deps.sh`
and `wrapped-libraries.sh` taught the new crates; everything in the build image.

**Performance goals**: SC-001 — the link open and the hellos agreed in under 200 ms on a small board.

**Constraints**: no timer where an event exists; every queue bounded; the adapter never makes the driver
wait.

## Standards Consulted

`EGREGORA_STANDARDS_DIR` is not set on this machine: no clause below was checked against its text.

| ID | Clauses | Text checked | What it decides in this plan |
|---|---|---|---|
| `LIT-CYGNUS` | specs 004 (FR-025), 007, 013 (FR-013) | yes — the repository, read on 2026-12-26 | Dialing a key, the members' table, the path a connection takes |
| `LIT-IROH` | its path model and path selector, 1.7.0 | yes — the 1.7.0 source, read on 2026-12-26 | A path is IP or relay; tiers, then the round-trip time, a 5 ms margin |
| `RFC-9000` | §2, §10.2 | no — clause not verified | A stream per link; closing drops what is undelivered |
| `RFC-9002` | §5 | no — clause not verified | The smoothed round-trip time |
| `NIST-800-53` | SC-5 | no — clause not verified | Every queue bounded |

## Philosophy and Goals

This step serves **G5** (any network, any machine) through **T7**: the default network layer fits
through the contract every network layer meets; **G3** (only members are heard) through **T2** and
**T3**: every link is a connection cygnus proved and admitted; and **G2** (members find each other)
through **T1** and **T3**: a member is dialed by its key, from the record its owner signed when there is
one.

## Constitution Check

*Before Phase 0, and again after Phase 1: both pass, with one justified exception (Complexity
Tracking).*

| Principle or rule | Verdict |
|---|---|
| I The overlay, only; rules 4, 8 | pass — the adapter makes no key and stores nothing; the core still opens nothing |
| II Fail closed | pass — a malformed address, a stream with another tag, no stream in time, a full queue: each refuses or closes |
| III Any network layer, one contract; rule 6 | pass — cygnus's adapter, in egregora, behind a feature, meets the contract and declares what it gives |
| IV Only members are heard; rule 5 | pass — only connections cygnus proved and admitted become links |
| V–VIII | not touched |
| IX Bounded; rule 7 | pass — an address of 256 bytes, 64 messages and 256 KiB waiting per link, 5 s to take a stream or to close |
| X Sovereign; rule 27 | pass — the adapter dials only addresses the core asks for; no relay or table but the application's cygnus endpoint's |
| XI Audited cryptography; rules 1–3 | pass — none in the library; the tests' AWS-LC, through cygnus's crate, asked for and accepted |
| XII Opaque library | **exception** — the adapter's constructor takes a `cygnus-core` endpoint, and the adapter names `tokio`, cygnus's runtime (Complexity Tracking) |
| XIII Explicit errors | pass — the adapter's error and every refused address say what, on what, why |
| XIV Distrust of packages | pass — one optional dependency, one for the tests; the ceiling measured |
| XV Standards complied with; rule 19 | pass, with every clause not read marked |
| XVI Event-driven | pass — the round-trip time and the path on events; the 5 s waits are the only timers, where no event exists |
| XVII Ready for a microcontroller | pass — the address format is pure; the rest at the edge, behind its feature |
| XVIII Zero-cost abstractions | pass — generic over the endpoint's store; no dispatch per message |
| Rules 9–13 (code shape) | pass by review, at every task |
| Rules 16, 25, 26 (tests and builds) | pass — throwaway keys, the build image unchanged, incremental builds, no route out |

## Open Specification Deviations

*GATE: passes — the one row of `specs/deviations.md` is this plan's own.*

| Specification | Requirement | What the code does today | Does this plan fix it? |
|---|---|---|---|
| `specs/001-links/spec.md` | FR-012 | No adapter for cygnus | yes |

## Standards Deviations Found

None.

## Impact on the Living Specification

| Specification | Requirement | Change |
|---|---|---|
| `specs/001-links/spec.md` | FR-012 | `[pending]` → `[implemented]`; its row leaves `specs/deviations.md` |
| `specs/001-links/spec.md` | User Story 1 | its Independent Test: endpoints that admit each other, not chains of one network (R10) |
| `specs/001-links/spec.md` | FR-003, *The contract* | the class of a path is direct or relayed (already amended on this branch); the code follows |
| `specs/001-links/spec.md` | SC-001 | measured, the measure in the PR |
| `specs/standards.md` | `LIT-IROH` | 1.7.0, read on 2026-12-26 |

## Project Structure

### Documents of this feature

```text
specs/001-links/
├── spec.md
├── plan.md              # This file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   └── cygnus.md        # The adapter's interface and its address format
├── tasks.md             # Phase 2 (/speckit-tasks)
└── features/005-cygnus-adapter/   # where the six above move when the work closes
```

### Source code

```text
Cargo.toml                               # the workspace
crates/egregora/Cargo.toml               # the feature cygnus; the tests' dependencies
crates/egregora/src/lib.rs               # the module, behind its feature
crates/egregora/src/contract.rs          # PathClass: Direct, Relayed
crates/egregora/src/sim/mod.rs           # no local paths
crates/egregora/src/cygnus/mod.rs        # new: the adapter
crates/egregora/src/cygnus/address.rs    # new: the address format, pure
crates/egregora/src/cygnus/tests.rs      # new
tests/contracts/cargo-deps.sh            # the closed lists; no backend outside the tests
tests/contracts/wrapped-libraries.sh     # cygnus_core in cygnus/ alone; AWS-LC in the tests alone
docs/cygnus.md                           # new
README.md, docs/organization.md (if it lists modules), AGENTS.md
```

**Structure decision**: the adapter is one module, `cygnus/`, the only place egregora names
`cygnus-core`; its address format is a pure file of its own. The tests' backend is cygnus's published
one.

## Complexity Tracking

| Violation | Why it is needed | Simpler alternative rejected because |
|---|---|---|
| Principle XII: `egregora::cygnus::Cygnus::new` takes a `cygnus-core` endpoint in a public signature | The adapter carries links on the endpoint the application built with its own keys, policy and backend; there is nothing else to carry them on | egregora building the endpoint itself would take cygnus's options, credentials, policy and backend instead — more of cygnus in the signature, not less; re-exporting cygnus's types from egregora would make them egregora's to keep |
| Principle XII: `tokio` named in `cygnus/` as well as in the driver (found while implementing) | The adapter's tasks run on cygnus's runtime: a connection, a stream and an event subscription of cygnus are tokio's futures, so the module that wraps cygnus waits on them where cygnus does; `tests/contracts/wrapped-libraries.sh` allows `tokio` in `cygnus/` alone besides the driver | Reaching tokio through crate-internal helpers of the driver would name it one module further away while the adapter still depended on it; the day cygnus runs on another runtime, its adapter changes with it, in its one module |

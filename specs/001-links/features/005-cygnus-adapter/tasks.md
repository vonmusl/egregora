---

description: "Task list of cygnus's adapter (001 FR-012)"
---

# Tasks: cygnus's adapter

**Input**: the design documents in `specs/001-links/` — [plan.md](plan.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/cygnus.md](contracts/cygnus.md), [quickstart.md](quickstart.md) — and
the specification [001-links](../../spec.md)

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/; `cygnus-core` 0.2.0 and
`cygnus-aws-lc` 0.1.0 on crates.io (both published)

**Tests**: the native tests and the contracts in `tests/contracts/` are part of the delivery. A requirement ends as `no test` only when its task says why it cannot be tested without a real network.

**Organization**: one story, 001's User Story 1, which this feature closes; the change to the path's class
(research R9) is foundation, since the contract and the simulated network carry it.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency)
- **[Story]**: the user story the task belongs to (US1)
- Every description carries the exact file path

## Path Conventions

- **Code**: `crates/egregora/src/cygnus/` — the module map is in `docs/organization.md`
- **Native tests**: `crates/egregora/src/cygnus/tests.rs` (two endpoints on loopback, in the test container, no route out) and `crates/egregora/src/cygnus/address.rs` (`#[cfg(test)]`, pure)
- **Contracts**: `tests/contracts/<contract>.sh`, run by `tests/run.sh`
- **Formats**: the adapter's address carries its version, `1` ([contracts/cygnus.md](contracts/cygnus.md)); nothing older exists, so any other version is refused, naming it
- **Wrapping** (Principle XII): `cygnus_core` named only in `cygnus/`; `tokio` in `runtime.rs`, `runtime/` and `cygnus/`, whose tasks run on it; `cygnus_aws_lc` only in `cygnus/tests.rs`
- **Timers** (Principle XVI): the adapter's only waits are the accepting end's 5 s for the link's stream and the closing end's 5 s for the peer's close (research R4, R7); a task that adds another is wrong

---

## Phase 1: Setup

**Purpose**: the dependencies, the feature and the contracts that hold them (research R10, R11)

- [X] T001 Add to `crates/egregora/Cargo.toml`: `cygnus-core = { version = "0.2", optional = true, default-features = false }` with its reason as a comment; the feature `cygnus = ["dep:cygnus-core", "tokio"]`, in `default`; the development dependency `cygnus-aws-lc = "0.1"` with its reason (research R10)
- [X] T002 Teach `tests/contracts/cargo-deps.sh` the new names: `cygnus-core` in `egregora_dependencies`, `cygnus-aws-lc` in `egregora_dev` (the comment: the tests' backend, test code alone); measure the lock after the first build (T004) and write the new ceiling with what the new packages are
- [X] T003 [P] Teach `tests/contracts/wrapped-libraries.sh` the rules above: `tokio` also in `cygnus/`, `cygnus_aws_lc` in `cygnus/tests.rs` alone; a fixture under `tests/fixtures/wrapped-libraries/` that names `cygnus_aws_lc` outside it, refused
- [X] T004 Declare `pub mod cygnus;` behind the feature `cygnus` in `crates/egregora/src/lib.rs`; an empty `crates/egregora/src/cygnus/mod.rs`; run `sh tests/native.sh check` to make the lock, then `sh tests/run.sh contracts`
- [X] T005 [P] Add `src/cygnus/` and `docs/cygnus.md` to `docs/organization.md`

**Checkpoint**: the crate compiles with the feature on and off; the contracts pass

---

## Phase 2: Foundation (blocks the story)

**Purpose**: the path's class as iroh classes it, and the address format the adapter writes and reads

**⚠️ CRITICAL**: the story does not start before this phase ends

### Tests first

- [X] T006 [P] Address tests in `crates/egregora/src/cygnus/address.rs` (`#[cfg(test)]`): a key alone, a key with an IPv4 and an IPv6 locator, written and read back byte for byte against a fixed vector; as many locators as fit in 256 bytes and no more; refused, each naming why: fewer than 33 bytes, version `2`, family byte `5`, a cut locator, a byte after the last one

### Implementation

- [X] T007 `PathClass` becomes `Direct` and `Relayed` in `crates/egregora/src/contract.rs` (research R9): `Local` removed, `Capabilities::path_class` documented as "direct or relayed"; whatever still names `Local` in `crates/egregora/src/sim/mod.rs`, `crates/egregora/tests/groups.rs` and `docs/` follows
- [X] T008 The address format in `crates/egregora/src/cygnus/address.rs`, on `core` and `alloc` alone (Principle XVII): `address(key, locators) -> Address` and `read(&Address) -> Result<(MemberKey, Vec<SocketAddr>), Error>` as [contracts/cygnus.md](contracts/cygnus.md) states them, strict
- [X] T009 The adapter's error in `crates/egregora/src/cygnus/mod.rs` (data model): `NoRuntime`, `Address { why }`, each naming what, on what, why (Principle XIII)

**Checkpoint**: addresses written and read; the path's class is direct or relayed everywhere

---

## Phase 3: User Story 1 - Two members link over cygnus (Priority: P1) 🎯 MVP

**Goal**: egregora runs over a cygnus endpoint: links on connections cygnus admitted, named by the keys
cygnus proved, with their round-trip time and path (001 FR-012)

**Independent Test**: start two cygnus endpoints on loopback with throwaway keys, each admitting the
other by its key, on `cygnus-aws-lc`'s profile; run egregora on each with cygnus's adapter; dial one from
the other; see the link open on both, each naming the other's key, and the hellos agree

### Tests for User Story 1

> **Write these tests FIRST and make sure they FAIL before the implementation**

- [X] T010 [US1] The tests' endpoints in `crates/egregora/src/cygnus/tests.rs`: a key from a fixed seed each, no chain, a policy of the test's that admits the one key it expects and refuses any other, the members' protocol on, `cygnus_aws_lc::AwsLc::recommended()`, listening on loopback with no relay — one helper every test below starts from
- [X] T011 [US1] Linking test in `crates/egregora/src/cygnus/tests.rs`: a host on each endpoint (`Host::start` over the adapter), one group joined by both, the second given the first as its contact; the link open on both ends with the other's key, the hellos agreed (the views show each the other as a neighbour); the time from the dial to both views measured and held under 200 ms (SC-001), and printed
- [X] T012 [P] [US1] Delivery test in `crates/egregora/src/cygnus/tests.rs`: on an adapter driven directly (its events read by the test), a message each way, then a close from one end; every message received before the link closes on both ends, the closing end's reason egregora's own, the other's `Network`
- [X] T013 [P] [US1] Protocol test in `crates/egregora/src/cygnus/tests.rs`: an adapter on `Protocol::Members` over an endpoint bound without the members' protocol; a dial reports `DialFailed` at once, its cause naming the protocol (research R2)
- [X] T014 [P] [US1] Table test in `crates/egregora/src/cygnus/tests.rs`: one endpoint the network's root, the other in its network; the root's record taken into the other's table (`Members::take`); a dial whose address names no locator opens the link through the record's locators (research R3)
- [X] T015 [P] [US1] Measures test in `crates/egregora/src/cygnus/tests.rs`: a link opened reports its round-trip time and `PathClass::Direct` on both ends (research R8)
- [X] T016 [P] [US1] Bounds test in `crates/egregora/src/cygnus/tests.rs`: a send past 64 messages or 256 KiB waiting on a link refused with `SendError`, naming the bound (research R5); a stream the peer opens with another tag closes the connection (research R4)

### Implementation for User Story 1

- [X] T017 [US1] `Cygnus<S>` in `crates/egregora/src/cygnus/mod.rs`: `new(endpoint, protocol, events)` refusing outside a tokio runtime; the accepting task on the protocol's accept (`Endpoint::accept_members` or `accept`), taking each connection's stream of tag 0 within 5 s, else closing it; `capabilities` as the contract lists them; `local` the endpoint's key and locators as an address (research R1, R2, R4)
- [X] T018 [US1] `dial` in `crates/egregora/src/cygnus/mod.rs`: the address read (refused → `DialFailed` naming why); no locator, or a record for the key in `Endpoint::members`, dials with none, else the address's locators; on the protocol's dial (`dial_members` or `dial`); the stream of tag 0 opened; `Opened` reported with the proven key; a failed dial reported as `DialFailed` with cygnus's reason (research R2, R3, R4)
- [X] T019 [US1] A link's tasks in `crates/egregora/src/cygnus/mod.rs`: its queue (64 messages, 256 KiB), the writer sending every message waiting in one call, the reader reporting each message, the end of the peer's stream or a failure closing the link with its reason; `send` and the bound (research R5, R6)
- [X] T020 [US1] `close` in `crates/egregora/src/cygnus/mod.rs`: the stream finished after the queue, the peer's close awaited at most 5 s, then the connection closed with code 0; no `Closed` reported for a link egregora closed (research R7)
- [X] T021 [US1] The measures in `crates/egregora/src/cygnus/mod.rs`: at the opening, the round-trip time and the class; then on cygnus's `Event::Path` for the peer's key and with each message received, the class when it changed and the time when it moved by 5 ms or more (research R8)
- [X] T022 [P] [US1] `docs/cygnus.md`: what the adapter is, its protocol, its address format, a link's life, the measures, its bounds and waits; one example of an application starting a host over it

**Checkpoint**: User Story 1 works and is verified on its own; SC-001 measured

---

## Phase 4: Closing — the specification becomes the truth again

**Purpose**: no commit leaves the specification and the code disagreeing. This phase is not optional and not the last thing remembered: it is what ends the feature.

- [X] T023 In `specs/001-links/spec.md`: FR-012 `[pending]` → `[implemented]` with its **Standard**, **Code** and **Test**; User Story 1's Independent Test speaks of endpoints that admit each other (research R10); SC-001's measure into the PR
- [X] T024 Remove the FR-012 row from `specs/deviations.md`, in the same commit that changes its state; the list ends empty
- [X] T025 [P] In `specs/standards.md`: `LIT-IROH` read at 1.7.0, on 2026-12-26; `LIT-CYGNUS` at `cygnus-core` 0.2.0
- [X] T026 [P] Correct in `docs/` and `README.md` what the feature made false: `docs/contract.md` (the path's class), `docs/sim.md`, the README's road and its line on the cygnus adapter
- [X] T027 Run `mise run test`, `mise run lint`, `mise run clippy` and `mise run spec-status` (expect 25 implemented, no deviation); prune the build output no longer used
- [X] T028 Run `/speckit-converge` until nothing is left to add
- [X] T029 Move plan.md, research.md, data-model.md, quickstart.md, contracts/ and this tasks.md to `specs/001-links/features/005-cygnus-adapter/` (`git mv`) in the PR that closes the work

---

## Dependencies & Execution Order

### Between phases

- **Setup (Phase 1)**: no dependencies
- **Foundation (Phase 2)**: depends on Setup — BLOCKS the story
- **User Story 1 (Phase 3)**: depends on Foundation
- **Closing (Phase 4)**: depends on the story

### Within the story

- T010 before every other test; the tests (T011–T016) written and failing before T017
- T017 before T018–T021 (they live on the adapter it builds); T019 before T020 (closing drains the queue)
- T022 once T017–T021 hold

### What can run in parallel

- T003 and T005 in Phase 1; T006 beside T007
- T012–T016 once T010 exists; T022 beside the closing's T025–T026

---

## Implementation Strategy

### MVP first

1. Setup, then Foundation: the path's class and the address format
2. User Story 1: T011 is the story's proof; the others bound and measure it
3. **STOP and VERIFY**: `sh tests/native.sh test cygnus`

### Incremental delivery

1. Setup + Foundation → the crate builds with cygnus, addresses tested
2. User Story 1 → two members link over cygnus (the story closed)
3. Closing → the specification describes what the code does; egregora 0.2's gate (an empty list of deviations) passes

---

## Notes

- [P] tasks = different files, no dependency
- The [Story] label ties the task to its user story, for traceability
- Make sure the test fails before implementing
- One commit per task or per logical group
- Every test runs in the build image, with no route out; the tests' keys are throwaway seeds

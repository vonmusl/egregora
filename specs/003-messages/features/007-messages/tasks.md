---

description: "Task list of messages, step 0.2 (003 FR-001 to FR-018; 001 FR-010, FR-015, FR-016)"
---

# Tasks: Messages

**Input**: the design documents in `specs/003-messages/` — [plan.md](plan.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/wire.md](contracts/wire.md), [contracts/api.md](contracts/api.md),
[quickstart.md](quickstart.md) — and the specifications [003-messages](../../spec.md) and
[001-links](../../../001-links/spec.md)

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/; constitution 2.0.0

**Tests**: the native tests, the scenarios over the simulated network and the contracts in
`tests/contracts/` are part of the delivery.

**Organization**: the protocol's version 2, the hop pair, the lanes, the window, the signed encoding
and the limits are foundation: every story needs them. Then one phase per user story of 003, in
priority order.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency)
- **[Story]**: the user story of 003 the task belongs to (US1 to US5)
- Every description carries the exact file path

## Path Conventions

- **Code**: `crates/egregora/src/messages/` (new, pure), `wire.rs`, `core/`, `contract.rs`, `runtime.rs`,
  `sim/`, `cygnus/` — the module map is in `docs/organization.md`
- **Native tests**: `crates/egregora/src/messages/*` (`#[cfg(test)]` files beside each), `wire.rs`'s
  vectors, `core/tests.rs`, `crates/egregora/tests/groups.rs` (the scenarios over the simulated
  network), `cygnus/tests.rs` (two endpoints on loopback)
- **Formats**: the protocol's version 2 ([contracts/wire.md](contracts/wire.md)); version 1 leaves, so a
  hello that names only 1 has no version in common
- **Wrapping** (Principle XII): `ed25519_dalek` named only in `messages/signed.rs` and in test code
- **Timers** (Principle XVI): one per group, `TimerKind::Spread`, for the waits' safety deadline; a
  task that adds another is wrong

---

## Phase 1: Setup

**Purpose**: the dependency, the build profile, the contracts, the module

- [x] T001 Add to `crates/egregora/Cargo.toml`: `ed25519-dalek = { version = "3", default-features = false }` with its reason as a comment (research R3); in `Cargo.toml`, `[profile.dev.package.ed25519-dalek]`, `curve25519-dalek` and `sha2` at `opt-level = 3`, with the reason (research R17)
- [x] T002 Teach `tests/contracts/cargo-deps.sh` `ed25519-dalek` in `egregora_dependencies`; check the lock's count is unchanged (research R3)
- [x] T003 [P] Teach `tests/contracts/wrapped-libraries.sh` that `ed25519_dalek` is named only in `messages/signed.rs` and in test code; a fixture under `tests/fixtures/wrapped-libraries/` naming it elsewhere, refused
- [x] T004 Declare `pub mod messages;` in `crates/egregora/src/lib.rs`, with empty `messages/{mod,window,signed,tree,limits}.rs`; `sh tests/native.sh check`, then `sh tests/run.sh contracts`
- [x] T005 [P] Add `src/messages/` and `docs/messages.md` to `docs/organization.md`

**Checkpoint**: the crate compiles; the contracts pass

---

## Phase 2: Foundation (blocks every story)

**Purpose**: version 2 of the protocol, the hop pair, the lanes, the window, the signed encoding, the
limits, and the new shape of the interface

**⚠️ CRITICAL**: no story starts before this phase ends

### Tests first

- [x] T006 [P] Vectors in `crates/egregora/src/wire/tests.rs`: every message of version 2 — types 1 to 13, each announcement and selector form — encoded with fixed keys, a fixed signature and fixed addresses, byte for byte; a non-shortest head of each, refused; a hop pair of 0, refused; a frame of 65 names, a range of 1025, a content name of 65 bytes, a signature of 63, each refused naming the field; a hello naming only 1, no version in common
- [x] T007 [P] Window tests in `crates/egregora/src/messages/window/tests.rs`: in order, out of order, a repeat, 1023 and 1024 behind the top, a jump past the window, a greater incarnation resetting it, a lower one refused, sequence 0, the member's own, the 8193rd origin refused; `check` changes nothing, `mark` alone does (research R2)
- [x] T008 [P] Signed-encoding tests in `crates/egregora/src/messages/signed.rs` (`#[cfg(test)]`): a signature made by a test signer checks; one over another group, another body, another sequence, another content name fails; a key of small order and a non-canonical signature fail the strict check; the signed bytes against a fixed vector (research R3)
- [x] T009 [P] Limits tests in `crates/egregora/src/messages/limits.rs` (`#[cfg(test)]`): the defaults; each limit at both ends of its range taken, one past each refused naming the option, the value and the range; minimum above maximum refused (research R15)
- [x] T010 [P] Link tests in `crates/egregora/src/core/tests.rs`: the hop pair — a growing count passes, a count that does not grow, a zero, an incarnation below one heard on another link each close the link as malformed naming the hop; the rate limits types 1 to 6 alone; a full link keeps messages in order and hands them over on `Ready`; a body that does not fit waits as its name; a lane over its bound closes the link as stuck (001 FR-010, FR-015, FR-016; research R7, R12)

### Implementation

- [x] T011 Version 2 in `crates/egregora/src/wire.rs`: `VERSIONS = [2]`; the hop pair in every message after the hello; `Kind` and `Message` for types 7 to 13 with `Announcement` and `Selector`; the bounds of [contracts/wire.md](contracts/wire.md); `Cause::Hop`; encoding of the signed bytes (research R8)
- [x] T012 [P] The contract in `crates/egregora/src/contract.rs`: `SendError::full`, `LinkEvent::Ready { link }`, `TimerKind::Spread(GroupId)`, `StartError::Signer`, `StartError::Incarnation`; the contract's table row for full and ready (001 FR-016)
- [x] T013 [P] The window in `crates/egregora/src/messages/window.rs`: `Window` (incarnation, top, 16 words), `Windows` bounded by the group's origins, `check`, `mark`, the refusals (research R2)
- [x] T014 [P] The signed encoding in `crates/egregora/src/messages/signed.rs`: the trait `Signer`, the trait `Judge` and `Verdict`; the signed bytes; `check` with ed25519-dalek's strict verification over a key decompressed once; the probe a signer is checked with (research R3, R4, R5)
- [x] T015 [P] The limits in `crates/egregora/src/messages/limits.rs`: `Limits` with its defaults and `validate`; `Config` gains `credential` and `messages`, validated whole in `crates/egregora/src/core/mod.rs` (research R15)
- [x] T016 The hop pair and the lanes in `crates/egregora/src/core/links.rs` and `core/router.rs`: the host's count and incarnation; per link the last pair; per member the greatest incarnation, 8192, the one heard from longest ago with no open link forgotten; the rate on types 1 to 6; the lane of each link — full, waiting, names — and its hand-over at the end of each turn and on `Ready`; stuck links closed (001 FR-010, FR-015, FR-016; research R7, R12)
- [x] T017 The driver in `crates/egregora/src/runtime.rs`: `Host::start` takes the signer and the incarnation, checks both (`StartError::Signer`, `StartError::Incarnation`); `Host::join` takes the judge; a send refused as full goes back to the core as full, any other closes; `Ready` reaches the core (contracts/api.md)
- [x] T018 [P] The simulated network in `crates/egregora/src/sim/mod.rs`: each member's Ed25519 key from the seeded generator and a signer over it in test code; a judge per member that takes everyone unless the test sets one; `publish`, `send`, `judge_again` and the members' events reachable from a test; the network never fills (research R17)
- [x] T019 [P] cygnus's adapter in `crates/egregora/src/cygnus/mod.rs`: a send past the queue refused as full; `Ready` once the queue drained to half; tests in `cygnus/tests.rs` (research R12)

**Checkpoint**: version 2 links open and carry the views' messages; every test of 0.1 passes on it

---

## Phase 3: User Story 1 - A member says something once, and the whole group hears it (Priority: P1) 🎯 MVP

**Goal**: publish, a tree per origin, eager bodies and lazy names, each message applied once

**Independent Test**: a thousand simulated members; one message, then several at once; each applied once
by every member; the bodies per link counted (SC-001, SC-002)

### Tests first

- [x] T020 [P] [US1] Tree tests in `crates/egregora/src/messages/tree/tests.rs`: a new origin's tree with every neighbour eager; a neighbour taken eager in every tree; a body to the eager, a name to the others, never to the sender or a known holder; a duplicate prunes that origin alone; the eager bound per class — under 16 KiB direct, none relayed, unknown direct; names framed 64 and 16 KiB at a time, a range per consecutive run; the 8193rd origin forgets the oldest unpinned tree (research R9, R10)
- [x] T021 [P] [US1] Group tests in `crates/egregora/src/messages/tests.rs` and `runtime/tests.rs`: publish names from sequence 1 and gives the name; a body over the bound, a group left, refused naming why; a message received is checked, applied once, relayed, heard by the subscription with its origin, name and body (FR-001, FR-006, FR-015)
- [x] T022 [P] [US1] Scenarios `a_message_reaches_everyone` (SC-001) and `a_settled_tree_carries_each_body_once` (SC-002) in `crates/egregora/tests/groups.rs`

### Implementation

- [x] T023 [US1] The tree in `crates/egregora/src/messages/tree.rs`: neighbours by slot (16), origins with eager mask, parent and trial, kept bodies and names, `joined`, `left`, `carried`, `accept`, `repeated`, `pruned`, `wanted`; its actions (research R9, R10)
- [x] T024 [US1] A group's messages in `crates/egregora/src/messages/mod.rs`: `publish` (sign, name, apply, spread); `receive` for types 8 to 11 (window check, signature, judge, mark, tree); `Name`; the events `Message`; the refusals counted (FR-001 to FR-003, FR-006 to FR-009, FR-015, FR-016)
- [x] T025 [US1] The group in `crates/egregora/src/core/mod.rs`: `Messages` beside the views; the views' neighbours taken and dropped told to the tree; the link's round-trip time and class told to it; types 7 to 13 routed to it, from neighbours alone; its actions turned into messages on the lanes (FR-007, FR-008)
- [x] T026 [US1] `Group::publish` in `crates/egregora/src/runtime.rs` and `core/router.rs`, with `PublishError` (FR-001, FR-018)

**Checkpoint**: a thousand simulated members each apply every message once

---

## Phase 4: User Story 2 - Only members are heard (Priority: P1)

**Goal**: the judge, its verdicts, held messages and credentials; a forged copy spends nothing

**Independent Test**: a broken signature, a refused origin, a forged copy before the genuine one, a held
origin judged again (SC-004)

### Tests first

- [x] T027 [P] [US2] Group tests in `crates/egregora/src/messages/tests.rs`: a broken signature dropped, counted, never relayed; a refused origin the same; a held origin's message waits, unmarked, a second copy dropped as its repeat, taken on `judge_again`; the oldest held dropped past the bound; the judge asked once per origin, again when its credential changes or on `judge_again` (FR-003, FR-004)
- [x] T028 [P] [US2] Credential tests in `crates/egregora/src/messages/tests.rs`: an origin's credential sent once per neighbour before its first message, again when it changed, again on a new link to the same member; the receiver's credentials bounded by bytes, one past refused and the origin judged with none (FR-005)
- [x] T029 [P] [US2] Scenarios `a_forgery_spends_nothing` (SC-004) and `a_held_origin_waits` in `crates/egregora/tests/groups.rs`

### Implementation

- [x] T030 [US2] The judge and the held messages in `crates/egregora/src/messages/mod.rs`: the verdict kept per origin; `Hold` keeps the message checked and unmarked; `judge_again` (FR-004; research R5)
- [x] T031 [US2] Credentials in `crates/egregora/src/messages/mod.rs`: per origin the credential and the mask of neighbours it went to; type 7 sent before an origin's first message on a link; the receiver's bound; `Group::credential` (FR-005; research R6)
- [x] T032 [US2] `Group::judge_again` and `Group::credential` in `crates/egregora/src/runtime.rs` and `core/router.rs`

**Checkpoint**: only what the judge takes is applied or relayed

---

## Phase 5: User Story 3 - A body that does not come is asked for (Priority: P1)

**Goal**: waits, the safety deadline, the one timer, trials, gone and lost

**Independent Test**: a fifth of a thousand members leave while ten publish; every message applied by
every member that stays (SC-003)

### Tests first

- [x] T033 [P] [US3] Tree tests in `crates/egregora/src/messages/tree/tests.rs` and `messages/tests.rs`: a name with no eager neighbour able to push asks at once; a parent's link closing asks the next announcer at once; the deadline from the round-trip time, 50 ms to 1 s, 1 s with none; the cheapest announcer first; each asked once; lost when none is left; a trial confirmed only by its candidate's body, cancelled otherwise with a prune; `gone` asks the next at once; a neighbour's greater incarnation ends the waits for its older ones; a frame over the bounds of waits refused whole (FR-011, FR-013; research R9, R11)
- [x] T034 [P] [US3] Group tests in `crates/egregora/src/core/tests.rs` and `messages/tree/tests.rs`: the timer armed at the earliest deadline, asked again only when it moves earlier, re-armed after it fires; kept bodies trimmed when one is kept and when the timer fires, never by a timer of their own (FR-011, FR-012)
- [x] T035 [P] [US3] Scenario `churn_loses_nothing` (SC-003) in `crates/egregora/tests/groups.rs`

### Implementation

- [x] T036 [US3] Waits in `crates/egregora/src/messages/tree.rs`: `announced` (frames admitted by their worst case first), `ask`, `expire`, `due`, `wake`, `uncarried`, `born`, `gone`, trials and the prunes they owe; kept bodies trimmed on events (FR-009, FR-011 to FR-013)
- [x] T037 [US3] The timer in `crates/egregora/src/core/mod.rs` and `core/router.rs`: `TimerKind::Spread` per group; the lost messages told as `Lost` (FR-011, FR-015; research R11)

**Checkpoint**: churn loses no message whose origin stays

---

## Phase 6: User Story 4 - A member hands a body to one neighbour (Priority: P2)

**Goal**: type 13, to one neighbour alone

**Independent Test**: a body from one member to a neighbour, heard there alone

- [x] T038 [P] [US4] Group tests in `crates/egregora/src/messages/tests.rs`: a body to a neighbour heard with the sender's key, never relayed; to a member that is not a neighbour, over the bound, refused naming why (FR-014)
- [x] T039 [P] [US4] Scenario `a_body_to_one_neighbour` in `crates/egregora/tests/groups.rs`
- [x] T040 [US4] `send` and the event `Direct` in `crates/egregora/src/messages/mod.rs`, `core/mod.rs`, `core/router.rs` and `runtime.rs`, with `SendToError` (FR-014, FR-018; research R14)

**Checkpoint**: two neighbours talk to each other alone

---

## Phase 7: User Story 5 - The same content, said by two members, is carried once (Priority: P3)

**Goal**: content names

**Independent Test**: the same content name published by two members, applied once by each member

- [x] T041 [P] [US5] Tests in `crates/egregora/src/messages/tree/tests.rs` and `messages/tests.rs`: a content name signed with its message; announced alone; a content applied under one origin settles another origin's wait for it; not asked for, applied or passed on again, its window still marked; the 8193rd content name forgets the oldest (FR-010; research R13)
- [x] T042 [P] [US5] Scenario `a_content_carried_once` in `crates/egregora/tests/groups.rs`
- [x] T043 [US5] Content names in `crates/egregora/src/messages/mod.rs` and `tree.rs`: the selector by content, the content names remembered, the waits settled across origins (FR-010)

**Checkpoint**: a content crosses each link once, whoever published it

---

## Phase 8: Polish and cross-cutting

- [x] T044 [P] Errors in `crates/egregora/src/messages/mod.rs` and `runtime.rs`: every refusal a typed error naming the operation, the origin or neighbour, the cause and the limit (FR-018); `Refusals` in `Counts` (FR-016)
- [x] T045 [P] `a_burst_keeps_its_links` in `crates/egregora/src/cygnus/tests.rs`: a thousand messages published at once over two endpoints, every link open, every message applied (001 FR-016) — and what it showed was missing: at most 32 requests in flight per neighbour, the rest stalled until one ends, and a body named back asked again, in `messages/tree.rs`, with tests in `messages/tests.rs` (FR-011; research R19)
- [x] T046 [P] SC-005: the timed test `messages_per_second` in `crates/egregora/tests/groups.rs`, `#[ignore]`, run alone after the parallel run by `tests/native.sh`; measured on the reference board in release (research R18)
- [x] T047 [P] `docs/messages.md` (new); `docs/wire.md` (version 2), `docs/core.md`, `docs/runtime.md`, `docs/contract.md`, `docs/sim.md`, `docs/cygnus.md`; `docs/organization.md`
- [x] T048 [P] `README.md` (the road: 0.2 done; what a member can do), `crates/egregora/README.md` (messages signed, the new calls, the status)
- [x] T049 Every requirement's state, Code and Test lines in `specs/003-messages/spec.md` and `specs/001-links/spec.md`; the rows out of `specs/deviations.md`; SC measures in the PR
- [x] T050 `mise run test`, `mise run clippy`, `sh tests/run.sh contracts`, `sh tests/lint.sh`, `sh specs/status.sh`; the leak check; the stale build outputs swept
- [x] T051 Converge: the plan's documents `git mv`'d to `specs/003-messages/features/007-messages/`; the PR

---

## Dependencies

- Phase 1 → Phase 2 → US1 → US2, US3 (either order) → US4, US5 (either order) → Phase 8
- In each phase, the tests first; tasks marked [P] in different files run together

## Implementation strategy

US1 alone is a working broadcast with every member trusted; US2 makes it safe; US3 makes it whole
under churn. Each phase ends with every test passing.

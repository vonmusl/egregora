---

description: "Task list of step 0.1, links and views"
---

# Tasks: Links and Views

**Input**: the design documents in `specs/001-links/` — [plan.md](plan.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md) — and the
specifications [001-links](../../spec.md) and [002-views](../../../002-views/spec.md)

**Prerequisites**: plan.md, the two spec.md, research.md, data-model.md, contracts/

**Tests**: the native tests and the contracts in `tests/contracts/` are part of the delivery. A requirement ends as `no test` only when its task says why it cannot be tested without a real network or board.

**Organization**: tasks are grouped by user story, so that each story can be implemented and verified on its own. Two specifications share this feature, so a story's label names its domain: **L** for `specs/001-links`, **V** for `specs/002-views` — `[V-US2]` is User Story 2 of 002-views.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency)
- **[Story]**: the user story the task belongs to (L-US1, V-US1...)
- Every description carries the exact file path

## Path Conventions

- **Code**: `crates/egregora/src/<module>` — the module map is in `docs/organization.md`
- **Native tests**: in the module itself (`#[cfg(test)]`) or in `crates/egregora/tests/groups.rs` for the simulated groups of the success criteria
- **Contracts**: `tests/contracts/<contract>.sh`, run by `tests/run.sh`
- **Formats**: the protocol carries version `1` ([contracts/wire.md](contracts/wire.md)); nothing older exists, so a hello sharing no version closes the link, naming both sides' versions
- **Documentation**: `docs/`, one document per module
- **Wrapping** (Principle XII): `tokio` named only in `runtime.rs`, `getrandom` only in `random.rs`, `cygnus-core` only in `cygnus/`; checked by `tests/contracts/wrapped-libraries.sh`
- **Timers** (Principle XVI): only the hello's deadline, an answer's deadline and a redial's wait (research R3, R12); a task that adds another is wrong

---

## Phase 1: Setup

**Purpose**: the workspace, the crate and the contracts the code brings (plan, *Technical Context*; research R2, R10, R11)

- [X] T001 Create the workspace `Cargo.toml` (one member `crates/egregora`, edition 2024, `rust-version` the image's Rust 1.97, `[workspace.lints]` as cygnus's, release and dev profiles) and `crates/egregora/Cargo.toml` with features `default = ["tokio", "os-random"]`, `tokio = ["dep:tokio"]`, `os-random = ["dep:getrandom"]`, and the direct dependencies of research R10, each with its reason as a comment: `tokio` 1.48 (`rt`, `sync`, `time`, `macros`; optional), `getrandom` 0.4 (optional), `thiserror` 2 — the feature `cygnus` comes with its story (Phase 8)
- [X] T002 Create `crates/egregora/src/lib.rs` declaring the modules `contract`, `wire`, `core` (with `links`), `views`, `random`, `sim` and `runtime` (behind `tokio`), re-exporting only the public surface of [contracts/api.md](contracts/api.md); `#![forbid(unsafe_code)]`
- [X] T003 Wire the spec-format twin as a test of the crate: `[[test]] name = "spec_format"`, `path = "../../tests/spec_format.rs"` in `crates/egregora/Cargo.toml`, as cygnus does
- [X] T004 [P] Adapt cygnus's `tests/contracts/cargo-deps.sh` into `tests/contracts/cargo-deps.sh`: the closed list `tokio getrandom thiserror` (and `cygnus-core` once Phase 8 adds it), no dev-dependency unless listed, no git, path or other registry source, no `[patch]` or `[replace]`; the lock ceiling measured after the first build (T006) and written with its reason; with its fixtures `tests/fixtures/cargo-deps/{good,bad}` and `bad.expect`
- [X] T005 [P] Adapt cygnus's `tests/contracts/wrapped-libraries.sh` into `tests/contracts/wrapped-libraries.sh` with the wrapping rules above, and its fixtures under `tests/fixtures/wrapped-libraries/`
- [X] T006 Run `mise run check` once to make the lock; set the ceiling of `tests/contracts/cargo-deps.sh` to the count measured; run `sh tests/run.sh contracts`
- [X] T007 [P] Add every new file and folder to `docs/organization.md`

**Checkpoint**: the crate compiles empty; the contracts pass

---

## Phase 2: Foundation (blocks the stories)

**Purpose**: the contract, the wire, randomness, the core with its links and hellos, and the simulated network every story's test runs on

**⚠️ CRITICAL**: no story starts before this phase ends

### Tests first

- [X] T008 [P] Wire vectors in `crates/egregora/src/wire.rs` (`#[cfg(test)]`): every message of [contracts/wire.md](contracts/wire.md) — the hello and types 1 to 6 — encoded with fixed keys and addresses, byte by byte, and decoded back; a non-shortest form of every head, an indefinite length, another major type, a wrong item count, an unknown type, a field out of its bound and a byte after the end each refused, naming the message type
- [X] T009 [P] Simulation tests in `crates/egregora/src/sim/mod.rs` (`#[cfg(test)]`): a link opens on both ends naming each other's key; messages arrive whole, in order, after the delay set; a cut closes both ends with its reason; a partition closes every link across it and refuses dials across it until healed; the same seed gives the same queue of events

### Implementation

- [X] T010 [P] The contract in `crates/egregora/src/contract.rs`: `MemberKey([u8; 32])`, `GroupId([u8; 32])`, `Address(Vec<u8>)` of at most 256 bytes, never read inside (001 FR-005), `Member { key, address }`, `LinkId(u64)`; `Capabilities` — required `proven_peer`, `confidential`, `reliable_ordered`, `link_events`, `dial`; optional `streams`, `rtt`, `path_class`, `interfaces`; `LinkEvent` (`Opened { link, peer, address, dialed }`, `Message { link, bytes }`, `Closed { link, reason }`, `DialFailed { address, cause }`, `Rtt { link, ms }`) and `Action` (`Dial`, `Send`, `Close`, `Timer { at, what }`, `Event`); `CloseReason` as data-model lists it, `NoAnswer` and `TooManyLinks` among them; the `Adapter` trait and the bounded `Events` channel of 128 (001 FR-004; research R6)
- [X] T011 [P] The wire in `crates/egregora/src/wire.rs`: `Message` — `Hello { group, versions }`, `Join { member }`, `ForwardJoin { member, ttl }`, `Neighbour { priority }`, `NeighbourAnswer { accepted }`, `Disconnect`, `Goodbye` —, "one definite CBOR array (RFC 8949 §4.2.1), written by egregora's own encoder in the shortest form, at most 64 KiB"; the strict decoder of [contracts/wire.md](contracts/wire.md), handed nothing over 64 KiB; `wire::Error` naming the type (001 FR-009)
- [X] T012 [P] Randomness in `crates/egregora/src/random.rs`: `trait Random: Send + 'static { fn next_u64(&mut self) -> u64; }`, a draw below `n` without bias, `OsRandom` behind `os-random`, and the seeded xoshiro256\*\* the simulation uses (research R4)
- [X] T013 The core in `crates/egregora/src/core/mod.rs`: `core::Group` for one group, with no input or output — `Input` (a link event, a timer fired, the time in monotonic milliseconds, a call) in, `Action`s out (001 FR-001); `Config` — "`group: GroupId`; `active: u8` (2–16, default 8); `reserve: u16` (4–256, default 32); `contacts: Vec<Member>` (at most 64)" —, validated whole, naming the first option out of its range (002 FR-010); `ConfigError` (depends on T010–T012)
- [X] T014 The links in `crates/egregora/src/core/links.rs`: per link its peer, who dialed, its state "opened → awaiting hello → open → gone"; the hello sent first each way, "`[0, group, versions]`", the highest version both name agreed; the hello's deadline of 5 s set as a timer when the link opens and cleared by the hello (001 FR-008); any message before the hello closed as `Malformed`
- [X] T015 The simulated network in `crates/egregora/src/sim/mod.rs`: `sim::Network` of [contracts/api.md](contracts/api.md) — "a queue of events by simulated time and then by order of insertion; every member a `core::Group`; links with a delay the test sets, cut and partitions applied as events; each capability declared or withheld per network; one seeded generator for every draw"; never a clock read, never a task spawned; keeping the contract — a link names its peer's key, delivers whole messages in order, reports opening and closing with the reason (001 FR-011; research R7)
- [X] T016 [P] Document `docs/contract.md`, `docs/wire.md`, `docs/core.md`, `docs/random.md` and `docs/sim.md`

**Checkpoint**: two simulated members open a link and agree their hellos

---

## Phase 3: User Story L-US3 - A link that does not keep the contract is refused (Priority: P1)

**Goal**: fail closed on what the network layer does not give: a required capability, a peer's key, a member's own key, a second link to one member; and the driver that runs a core over a real adapter (001 FR-002, FR-006, FR-007; research R6)

**Independent Test**: configure the simulated network to lack each required capability in turn; see egregora refuse it, naming the capability (001 SC-003)

### Tests for L-US3

- [X] T017 [P] [L-US3] Capability tests in `crates/egregora/src/sim/mod.rs` and `crates/egregora/src/runtime.rs` (`#[cfg(test)]`): each required capability withheld in turn, the network or the host refused, naming each one missing; a link opened without a peer key closed as `NoPeerKey`
- [X] T018 [P] [L-US3] One-link tests in `crates/egregora/src/core/links.rs` (`#[cfg(test)]`): two members dialing each other at once keep, on both ends, the link the greater key dialed, the other closed as `Duplicate`; a member that dials again while its older link is still open on the other end keeps the newer; a link whose peer is the member's own key closed as `OwnKey`

### Implementation for L-US3

- [X] T019 [L-US3] One link per member in `crates/egregora/src/core/links.rs`: "a second open link to the same key keeps the one the greater key dialed, and closes the other as `Duplicate`; when the same member dialed both, the newer stays" (001 FR-007, research R12); a link with the member's own key closed as `OwnKey`; a link without a peer key closed as `NoPeerKey` (001 FR-002); no link opened but by an `Action::Dial` (001 FR-006)
- [X] T020 [L-US3] The driver in `crates/egregora/src/runtime.rs`, feature `tokio`: `Host::start(adapter, events, random)` refusing an adapter whose capabilities lack a required one, naming each, with `StartError` (001 FR-002); `Host::join(config)` giving a `Group`; one task per group owning its core, fed the adapter's events from the channel of 128 and the timers' firings (`tokio::time`), carrying out its actions; `Group::contacts` and `Group::leave`
- [X] T021 [P] [L-US3] Document `docs/runtime.md`

**Checkpoint**: nothing that breaks the contract runs; a core runs over a real adapter

---

## Phase 4: User Story V-US1 - A member joins a group (Priority: P1)

**Goal**: joining through contacts, random walks, the active view and the reserve fed by joins (002 FR-001, FR-002, FR-008, FR-010)

**Independent Test**: on the simulated network, form a group of a hundred; start one more, given one contact; see its active view full and its reserve filled within two simulated seconds, with neighbours other than the contact (002 SC-001)

### Tests for V-US1

- [X] T022 [P] [V-US1] Join tests in `crates/egregora/src/views.rs` (`#[cfg(test)]`): contacts dialed in order until one accepts; the contact takes the joiner and passes the walk on; the walk's end and a member with one neighbour take the joiner; a member at the reserve walk's length keeps it in its reserve; a walk longer than 6 hops refused; no contact accepting told to the application as `NoContactAnswered`, the contacts tried again after the back-off; a member a join names taken as a neighbour only once its key is proven and its hello agreed (002 FR-008)
- [X] T023 [P] [V-US1] The join of 002 SC-001 in `crates/egregora/tests/groups.rs`: a group of a hundred, one more member given one contact, its active view full within two simulated seconds, with neighbours other than the contact

### Implementation for V-US1

- [X] T024 [V-US1] The views in `crates/egregora/src/views.rs`: `active` ("8 by default, 2–16") and `reserve` ("32 by default, 4–256"), the reserve never holding the member itself or a neighbour, a full one dropping one at random for a new one (002 FR-002, FR-003)
- [X] T025 [V-US1] The join in `crates/egregora/src/views.rs` and `crates/egregora/src/core/mod.rs`: `Join` and `ForwardJoin` with "The active walk's length 6 hops" and "The reserve walk's length 3 hops"; a link kept open only while its member is a neighbour or a step of the views is under way (002 FR-001, FR-008, FR-010); `JoinError` with the operation, the member and the cause (002 FR-011)
- [X] T026 [P] [V-US1] Document `docs/views.md`

**Checkpoint**: a member joins a simulated group — the MVP

---

## Phase 5: User Story V-US2 - A neighbour fails, and another takes its place (Priority: P1)

**Goal**: replacing a lost neighbour from the reserve, with requests by priority, answers within their deadline, and the back-off (002 FR-004, FR-005, FR-006)

**Independent Test**: on the simulated network, cut a member's links to two of its neighbours; see it fill its active view again from its reserve within two simulated seconds (002 SC-004)

### Tests for V-US2

- [X] T027 [P] [V-US2] Request tests in `crates/egregora/src/views.rs` (`#[cfg(test)]`): high priority only while the active view is empty and no other request of the member awaits an answer; a high request always taken, a neighbour drawn at random sent `Disconnect` and moved to the reserve; a low one taken only with room; a request unanswered for 5 s taken as refused, its link closed as `NoAnswer`, the next member of the reserve asked; the back-off "1 s, doubling up to 60 s; dropped from the reserve after 5 failures in a row"; no dial while the active view is full
- [X] T028 [P] [V-US2] The repair of 002 SC-004 in `crates/egregora/tests/groups.rs`: two neighbours cut, the active view full again within two simulated seconds; and a settled group with full views, left alone for a simulated hour, sends no message (002 FR-006)

### Implementation for V-US2

- [X] T029 [V-US2] The requests in `crates/egregora/src/views.rs`: `Neighbour { priority }` and `NeighbourAnswer { accepted }`; `asking_high`; one request in flight at a time, its answer awaited for "An answer to a request to become a neighbour 5 s" as a timer, then taken as refused and its link closed as `NoAnswer` (002 FR-004, research R12)
- [X] T030 [V-US2] The reserve's waits in `crates/egregora/src/views.rs`: "`{ member, wait: 1 s doubling to 60 s, failures: 0–5, due: u64 }`"; while the active view has room, a member drawn at random among those whose wait has passed and that no dial or link already reaches; one timer, the earliest due, set only while the view has room and a member waits (002 FR-005, FR-006)

**Checkpoint**: a member that loses neighbours gets them back

---

## Phase 6: User Story V-US3 - The group stays in one piece while members come and go (Priority: P1)

**Goal**: the reserve fed by events alone, so a churning group stays connected (002 FR-003)

**Independent Test**: a thousand simulated members; over a simulated hour a fifth leave and as many join; every member reachable from every other through active links within thirty simulated seconds of the churn stopping (002 SC-002)

### Tests for V-US3

- [X] T031 [P] [V-US3] Reserve tests in `crates/egregora/src/views.rs` (`#[cfg(test)]`): fed by the joins that reach it, the links that end — a neighbour lost, a peer that refused, a neighbour that made room — and the contacts given; an entry whose dial proves another key dropped
- [X] T032 [V-US3] The churn of 002 SC-002 in `crates/egregora/tests/groups.rs`, from seeds the test names, checking reachability over active links in every sample taken once the churn stops

### Implementation for V-US3

- [X] T033 [V-US3] What feeds the reserve, in `crates/egregora/src/views.rs` and `crates/egregora/src/core/mod.rs`: every event of 002 FR-003, and nothing on a timer; a dial that proves another key than the one the reserve held dropping the entry

**Checkpoint**: every P1 story of 002 verified

---

## Phase 7: User Story L-US2 - Every protocol is proven on a simulated network (Priority: P1)

**Goal**: the simulation is deterministic and fast enough to run a thousand members (001 FR-011)

**Independent Test**: a hundred simulated members through the views protocol twice from one seed and once from another; the two runs from one seed give the same events, in the same order, at the same simulated times (001 SC-002)

### Tests for L-US2

- [X] T034 [P] [L-US2] Determinism in `crates/egregora/tests/groups.rs`: the join and churn scenarios twice from one seed, compared event by event with their times, and once from another seed, which differs
- [X] T035 [L-US2] Scale in `crates/egregora/tests/groups.rs`: a thousand members for ten simulated minutes, timed in a release-profile run on this Raspberry Pi 4 against one minute (001 SC-004), reported, not asserted in debug

### Implementation for L-US2

- [X] T036 [L-US2] Whatever T034 and T035 find in `crates/egregora/src/sim/mod.rs`: no iteration over a hashed collection where order reaches an event; every draw from the network's one generator

**Checkpoint**: every P1 story verified but L-US1, which waits for `cygnus-core`

---

## Phase 8: User Story L-US1 - Two members link over cygnus (Priority: P1) ⛔ waits for `cygnus-core` on crates.io

**Goal**: the default adapter, over cygnus's admitted connections (001 FR-012; research R1)

**Independent Test**: two cygnus endpoints on loopback with throwaway keys and chains of one network; egregora on each with cygnus's adapter; one dials the other; the link opens on both, each naming the other's key, and the hellos agree in under 200 ms on a small board (001 SC-001)

**Blocked**: cygnus builds on iroh as released since 2026-12-16; `cygnus-core` is not yet on crates.io. Until it is, these tasks wait, 001 FR-012 stays `[pending]` with its row, and the feature closes without them (plan, *Impact on the Living Specification*).

### Tests for L-US1

- [ ] T037 [L-US1] Loopback test in `crates/egregora/src/cygnus/tests.rs`: two endpoints, throwaway keys and chains of one network, the link open on both ends with the proven keys, the hellos agreed, the time reported against 200 ms

### Implementation for L-US1

- [ ] T038 [L-US1] Add `cygnus-core` from crates.io behind the feature `cygnus`, on by default, to `crates/egregora/Cargo.toml`, `tests/contracts/cargo-deps.sh` and `tests/contracts/wrapped-libraries.sh`; measure the new lock ceiling
- [ ] T039 [L-US1] The adapter in `crates/egregora/src/cygnus/mod.rs`: links on connections cygnus admitted, under the protocol name the application gives — cygnus's members' protocol when it gives none —, the peer named by the key cygnus proved, addresses cygnus's means of dialing a key, the round-trip time and the class of path cygnus gives (001 FR-012)
- [ ] T040 [P] [L-US1] Document `docs/cygnus.md`

**Checkpoint**: two members link over cygnus

---

## Phase 9: User Story L-US4 - A link for another group, or another version, closes (Priority: P2)

**Goal**: groups kept apart, versions agreed (001 FR-008, FR-013)

**Independent Test**: on the simulated network, link two members of different groups, and two with no version in common; see each link close with its reason

### Tests for L-US4

- [X] T041 [P] [L-US4] Hello tests in `crates/egregora/src/core/links.rs` (`#[cfg(test)]`): another group closed as `OtherGroup { theirs }`; no common version as `NoCommonVersion { ours, theirs }`; no hello in 5 s as `HelloDeadline`; versions not ascending, repeated or more than 8 as `Malformed`
- [X] T042 [P] [L-US4] Groups test in `crates/egregora/tests/groups.rs`: one host in two groups over one simulated adapter, each group's views its own, no message of one on a link of the other

### Implementation for L-US4

- [X] T043 [L-US4] The hello's refusals in `crates/egregora/src/core/links.rs` (001 FR-008); one `core::Group` per group, a link belonging to the group its hello named (001 FR-013), in `crates/egregora/src/runtime.rs` and `crates/egregora/src/sim/mod.rs`

**Checkpoint**: L-US4 verified on its own

---

## Phase 10: User Story L-US5 - Without what is optional, egregora does without (Priority: P2)

**Goal**: optional capabilities used where declared, done without where not (001 FR-003)

**Independent Test**: run the views protocol on the simulated network with every optional capability off; see it reach the same views as with them on

### Tests for L-US5

- [X] T044 [P] [L-US5] In `crates/egregora/tests/groups.rs`: the join and repair scenarios with every optional capability off, and with each on, every member's views settled alike

### Implementation for L-US5

- [X] T045 [L-US5] In `crates/egregora/src/core/links.rs`: a round-trip time taken from `LinkEvent::Rtt` where declared, else measured from a request to its answer; the class of a path and the host's interfaces taken where declared and recorded for later steps; every message on one stream, in egregora's order, where streams are not declared

**Checkpoint**: L-US5 verified on its own

---

## Phase 11: User Story V-US4 - Neighbours are mutual (Priority: P2)

**Goal**: every active link held at both ends (002 FR-002)

**Independent Test**: sample the simulated group after it settles; every active link held in both members' active views; drop a neighbour and see the other end drop it too (002 SC-003)

### Tests for V-US4

- [X] T046 [P] [V-US4] Symmetry in `crates/egregora/tests/groups.rs`: every sample of a settled group, every active link at both ends; a neighbour dropped with `Disconnect` moves the sender to the receiver's reserve on both sides

### Implementation for V-US4

- [X] T047 [V-US4] `Disconnect` sent and handled in `crates/egregora/src/views.rs`, the receiver keeping the sender in its reserve (002 FR-002)

**Checkpoint**: V-US4 verified on its own

---

## Phase 12: User Story V-US5 - A member that leaves says so (Priority: P2)

**Goal**: the goodbye (002 FR-007)

**Independent Test**: have a member leave; see its neighbours fill their active views again at once, and none of them hold it in its reserve

### Tests for V-US5

- [X] T048 [P] [V-US5] Goodbye tests in `crates/egregora/src/views.rs` (`#[cfg(test)]`) and `crates/egregora/tests/groups.rs`

### Implementation for V-US5

- [X] T049 [V-US5] `Group::leave` sending `Goodbye` to each neighbour; on a goodbye, the sender dropped from the active view, kept out of the reserve, and the view filled again as 002 FR-004 does; `LeaveError`, in `crates/egregora/src/views.rs`, `crates/egregora/src/core/mod.rs` and `crates/egregora/src/runtime.rs`

**Checkpoint**: every P2 story verified

---

## Phase 13: User Story L-US6 - A broken message ends the link (Priority: P3)

**Goal**: the bounds of a link (001 FR-009, FR-010)

**Independent Test**: from a simulated peer, send a message over the bound and one with broken bytes; see each link close, naming the cause, and the other links unaffected (001 SC-005)

### Tests for L-US6

- [X] T050 [P] [L-US6] Bounds tests in `crates/egregora/src/core/links.rs` (`#[cfg(test)]`): a message over 64 KiB closed as `TooLarge` before a byte is decoded; broken bytes closed as `Malformed`, naming the type; "64 per second, in bursts of up to 64; the rest dropped and counted"; a link opening while the group holds 64 closed as `TooManyLinks` and counted; every other link untouched

### Implementation for L-US6

- [X] T051 [L-US6] In `crates/egregora/src/core/links.rs`: the size checked from the length; the token bucket per link "64 tokens, 64 per second, refilled from the time each message brings", no timer (research R8); the 64 links of a group (001 FR-010, research R12)

**Checkpoint**: L-US6 verified on its own

---

## Phase 14: User Story V-US6 - The application sees the views (Priority: P3)

**Goal**: the subscription (002 FR-009)

**Independent Test**: subscribe to the views; see both whole first, then each change when it happens

### Tests for V-US6

- [X] T052 [P] [V-US6] Subscription tests in `crates/egregora/src/runtime.rs` (`#[cfg(test)]`) and on the simulation: `Views { active, reserve }` first, then `NeighbourTaken`, `NeighbourDropped`, `ReserveTaken`, `ReserveDropped` as they happen, none missing

### Implementation for V-US6

- [X] T053 [V-US6] `GroupEvent` in `crates/egregora/src/core/mod.rs` as data-model lists it; `Group::subscribe` and `SubscribeError` in `crates/egregora/src/runtime.rs`, the whole views given under the group's task so nothing slips between them and the changes

**Checkpoint**: every story verified but L-US1

---

## Phase 15: Closing — the specification becomes the truth again

**Purpose**: no commit leaves the specification and the code disagreeing. This phase is not optional and not the last thing remembered: it is what ends the feature.

- [X] T054 Check every error of both domains against 001 FR-014 and 002 FR-011 — the operation, the peer's key and address where known, the cause, the limit — in `crates/egregora/src/`
- [X] T055 Measure on this Raspberry Pi 4, release profile, 001 SC-004; record it in `docs/sim.md`
- [X] T056 Update the state of every requirement of `specs/001-links/spec.md` (FR-001 to FR-014) and `specs/002-views/spec.md` (FR-001 to FR-011) — `[pending]` → `[implemented]`; 001 FR-012 stays `[pending]` until Phase 8 is done
- [X] T057 Remove from `specs/deviations.md` the row of every requirement that stopped being `[pending]` — in the same commit that changes its state
- [X] T058 Fill **Code** and **Test** of every requirement with the real paths
- [X] T059 [P] Correct in `docs/` and `README.md` (*The road to 1.0*) what the feature made false; every module has its document and its line in `docs/organization.md`
- [X] T060 Run `mise run test`, `mise run lint`, `mise run clippy` and `mise run spec-status` (expect 24 implemented and 001 FR-012 pending, or 25 once Phase 8 is done); prune the build artifacts no longer used
- [X] T061 Run `/speckit-converge` until nothing is left to add
- [X] T062 Move plan.md, research.md, data-model.md, quickstart.md, contracts/ and this tasks.md to `specs/001-links/features/001-links-and-views/` (`git mv`) in the PR that closes the work

---

## Dependencies & Execution Order

### Between phases

- **Setup (Phase 1)**: no dependencies
- **Foundation (Phase 2)**: depends on Setup — BLOCKS every story
- **L-US3 (Phase 3)**: depends on Foundation
- **V-US1 (Phase 4)**: depends on L-US3 (a neighbour is a member whose link kept the contract)
- **V-US2, V-US3 (Phases 5–6)**: depend on V-US1
- **L-US2 (Phase 7)**: depends on V-US1 to V-US3 (its scenarios run the views protocol)
- **L-US1 (Phase 8)**: depends on L-US3 and on `cygnus-core` being on crates.io — the only phase outside the repository's control
- **P2 stories (Phases 9–12)**: depend on every P1 story but L-US1; independent of each other
- **P3 stories (Phases 13–14)**: depend on Foundation and V-US1
- **Closing (Phase 15)**: depends on every story but L-US1

### Within each story

- Tests are written and FAIL before the implementation
- The type and its wire form before the code that sends it
- The core before the driver that runs it
- The story ends before the next priority starts

### What can run in parallel

- Setup: T004, T005, T007
- Foundation: T008–T012 and T016 (different files); T013 waits for T010–T012, T014 for T013, T015 for T014
- Every story's tests alongside each other, on their own files
- The P2 stories: L-US4 (`core/links.rs`), L-US5 (`core/links.rs`) one after the other; V-US4 and V-US5 (`views.rs`) one after the other; the two pairs alongside

---

## Implementation Strategy

### MVP first

1. Phases 1–2: Setup and Foundation
2. Phase 3: the contract enforced, the driver
3. Phase 4: V-US1 — **STOP and VERIFY**: a member joins a simulated group

### Incremental delivery

1. MVP → a member joins
2. V-US2, V-US3, L-US2 → the views repair themselves, and the simulation proves it deterministically
3. P2 stories → groups and versions apart, optional capabilities, mutual neighbours, the goodbye
4. P3 stories → broken messages, the subscription
5. Closing → the specifications describe what the code does
6. L-US1 whenever `cygnus-core` is published, in this feature if it comes before the closing, else in its own

---

## Notes

- [P] tasks = different files, no dependency
- The [Story] label ties the task to its user story and its domain, for traceability
- Make sure the test fails before implementing
- One commit per task or per logical group
- `EGREGORA_STANDARDS_DIR` is not set on this host: every clause stays `(clause not verified)` until the maintainer points it at the standards

---

## Phase 16: Convergence

**Purpose**: what `/speckit-converge` found between the plan's documents and the code, once every task
but T037–T040 was done. 001 FR-012 is the one unmet requirement, open in `specs/deviations.md` until
`cygnus-core` is on crates.io; every other finding is a document that said less, or other, than the
code does.

| ID | Gap | Severity | Source | Evidence |
|---|---|---|---|---|
| F1 | contradicts | MEDIUM | research R6, `docs/runtime.md` | one task per host, not per group: an inbound link belongs to no group until its hello names one, so the lobby is the host's (`crates/egregora/src/runtime.rs`, `core/router.rs`) |
| F2 | contradicts | MEDIUM | contracts/api.md | `core::Router` is the public core, not `core::Group`; `Adapter` is `Send` (not `Sync`), has `local()`, and `close` takes `&CloseReason`; `Group::id`, `Group::counts`, `StartError::NoRuntime` |
| F3 | contradicts | MEDIUM | contracts/api.md *The simulated network* | `new` and `add` return `Result`; `link` sets a delay; `views(member, group)`; `events` gives `Said`; `join`, `contacts`, `leave`, `crash`, `delay_all`, `trace` and the readers |
| F4 | unrequested | LOW | data-model *Link events*, *Group events* | `Opened.peer: Option<MemberKey>`; `Path`, `Interfaces`; `Action::Event { group, event }`; `CloseReason::Refused`, `Unneeded` and the limits each reason carries; `GroupEvent::Failed`, `LinkRefused.address` |
| F5 | contradicts | HIGH | 002 FR-001 to FR-004, edge cases, contracts/wire.md, data-model *A join* | the join and the repair as written missed 002 SC-001 and SC-004; the walks and the order of asking were changed and measured (research R13) |
| F6 | partial | LOW | plan *Source code* | the tree lacked `core/router.rs`, the unit tests' files, `src/testing.rs` and the contracts' fixtures; `tests/spec_format.rs` stays where it is, wired by path |
| F7 | partial | LOW | quickstart.md | 001 SC-004's measured time; where the leave and capability scenarios sit; the driver's scenario |

- [X] T063 [P] Correct research R6 and write `docs/runtime.md` for one task per host (F1)
- [X] T064 [P] Correct `contracts/api.md`: the adapter interface, `Host`, `Group`, `core::Router`, the errors (F2)
- [X] T065 [P] Correct `contracts/api.md` *The simulated network* (F3)
- [X] T066 [P] Complete data-model *Link events and actions*, `CloseReason`, the lobby and *Group events* (F4)
- [X] T067 Amend the pending 002 FR-001 to FR-004 and the edge case, `contracts/wire.md` *How a join travels* and data-model *A join*; record the measurements in research R13 (F5)
- [X] T068 [P] Complete the plan's source tree (F6)
- [X] T069 [P] Correct `quickstart.md` (F7)

A second pass found nothing left to add.

# Implementation Plan: Links and Views

**Branch**: `feature/001-links-and-views` | **Specification**: [spec.md](spec.md), with
[`specs/002-views`](../002-views/spec.md)

**Input**: every `[pending]` requirement of `specs/001-links` (FR-001 to FR-014) and `specs/002-views`
(FR-001 to FR-011) — egregor's step 0.1. This domain is the feature's main one, and holds its
documents.

## Summary

egregor's first step is the ground every later one stands on: a core with no input or output, the
contract a network layer keeps and the interface its adapter implements, typed messages in a
canonical encoding with their bounds, the hello that keeps groups apart, one link per member, the
views — a few neighbours chosen by each other and a reserve, changing only on events — and a
simulated network, deterministic from a seed, on which all of it is proven. A driver on tokio runs a
group's core over a real adapter. lynx's adapter, the default, cannot be built inside egregor while
`lynx-core` needs lynx's patched iroh: the plan proposes it lives in lynx's workspace (question 1).

## Questionnaire of design decisions

Under the maintainer's standing rule of 2026-12-16, each question is answered first from the designs
the maintainer pointed to and from lynx's principles, which come first; only what those leave open
goes to the maintainer, and no code is written before the answers.

| # | Question | Answer | From |
|---|---|---|---|
| 1 | Where does lynx's adapter live, when `lynx-core` builds only with lynx's patched iroh and egregor takes nothing but crates.io? | **Open — to the maintainer.** Proposed: in lynx's workspace, over egregor from crates.io; Principle III, FR-012 and SC-001 amended | R1 |
| 2 | One crate or several? | One crate, `egregor`, of modules, with the `tokio` and `os-random` features | R2 |
| 3 | What does the core take in and give out? | Link events, messages, timers, the time and the application's calls in; sends, dials, closes, timers and events out | R3 |
| 4 | Where do random choices come from? | A `Random` interface: the system's by default, a seeded one in the simulation | R4 |
| 5 | Which encoding? | egregor's own code for the CBOR subset its messages use, strict decoding | R5 |
| 6 | What does an adapter implement? | Capabilities, dial, send, close; its events on a bounded channel | R6 |
| 7 | How is the network simulated? | A discrete-event queue, no clock, no task, one seed | R7 |
| 8 | Which view sizes? | 8 neighbours, 32 in reserve | R9 |

## Technical Context

**Crates affected**: `egregor` (new, `crates/egregor`), the workspace's first crate.

**New dependencies**: `tokio` 1.48 (feature `tokio`), `getrandom` 0.4 (feature `os-random`),
`thiserror` 2 — each with its reason in [R10](research.md).

**Wire and disk formats**: egregor's protocol, version 1: the hello and the messages of the views
([contracts/wire.md](contracts/wire.md)). Nothing older exists; a hello with no version in common
closes the link, naming both sides' versions. Nothing is stored.

**Cryptography**: none in egregor's own code in this step. The network layer proves each peer's
Ed25519 key and encrypts each link; egregor takes the key it reports.

**Hosts and networks**: nothing in this step needs a real network: every scenario runs on the
simulated one. Over lynx, the adapter's own work confirms it (lynx's specification 014).

**Tests**: unit tests in every module; `crates/egregor/tests/` for the simulated groups of the success
criteria; the contracts `cargo-deps.sh` and `wrapped-libraries.sh`, new; everything in the build
image with no route out.

**Performance goals**: a thousand simulated members for ten simulated minutes in under a minute on a
Raspberry Pi 4 (001 SC-004); a member's active view full within two simulated seconds (002 SC-001,
SC-004).

**Constraints**: no input or output in the core; no timer where an event exists; every bound of both
specifications' tables.

## Standards Consulted

`EGREGOR_STANDARDS_DIR` is not set on this machine: no clause below was checked against its text. The
maintainer is asked to point it at the standards before implementation.

| ID | Clauses | Text checked | What it decides in this plan |
|---|---|---|---|
| `LIT-HYPARVIEW` | §4 | no — clause not verified | Views, joins by random walks, neighbour requests by priority |
| `LIT-MEMBERLIST` | the transport interface | no — clause not verified | An adapter behind an interface |
| `LIT-LIBP2P` | connection upgrade | no — clause not verified | What a link gives before a protocol runs on it |
| `RFC-9000` | §2 | no — clause not verified | Streams, an optional capability |
| `RFC-9002` | §5 | no — clause not verified | The smoothed round-trip time, an optional capability |
| `RFC-8949` | §3, §4.2.1 | no — clause not verified | The heads and the shortest form |
| `NIST-800-53` | SC-5, SI-10, SI-11 | no — clause not verified | Bounds, input validation, errors |
| `NIST-800-218` | PW.4.1 | no — clause not verified | The closed list of dependencies |

## Philosophy and Goals

This step serves **G5** (any network, any machine), through **T6** and **T7**: the core names no
network, and a contract and an interface are all a network layer must meet; **G3** (only members are
heard), through **T2** and **T3**: a link the network layer did not prove, or that comes from another
group, closes; **G6** (a foundation), through **T4** and **T7**: the views and the simulation are
mechanisms others build on; and it lays the ground of **G1** and **G4**, which steps 0.2 and 0.3 build
on these links and views.

## Constitution Check

*Before Phase 0, and again after Phase 1: both pass, with question 1 open.*

| Principle or rule | Verdict |
|---|---|
| I The overlay, only; rules 4, 8 | pass — no key made, nothing persisted, the core opens nothing |
| II Fail closed | pass — a missing capability, a missing key, another group, no common version, a broken message: each closes or refuses |
| III Any network layer, one contract; rule 6 | **pass once question 1 is answered** — the contract and interface are egregor's; where lynx's adapter lives is open |
| IV Only members are heard; rule 5 | pass — only links the network layer proved; nothing relayed in this step |
| V Said once | not touched — step 0.2 |
| VI The group stays awake | not touched — step 0.3; the views take the links' closings as events |
| VII Found without a server | partly — contacts the application names; beacon and seeds are step 0.4 |
| VIII Commands before cargo | not touched — step 0.5 |
| IX Bounded; rule 7 | pass — every table of limits enforced; the rate bucket needs no timer |
| X Sovereign; rule 27 | pass — nothing connects but what the application names |
| XI Audited cryptography; rules 1–3 | pass — no cryptography in this step |
| XII Opaque library, typed protocol | pass — every message typed and versioned; tokio and getrandom named only in their modules |
| XIII Explicit errors | pass — one error type per module |
| XIV Distrust of packages | pass — three direct dependencies; a lock ceiling |
| XV Standards complied with; rule 19 | pass, with every clause marked not verified until `EGREGOR_STANDARDS_DIR` is set |
| XVI Event-driven | pass — views change on events; the hello's deadline and the redial wait are the only timers |
| Rules 9–13 (code shape) | pass by review, at every task |
| Rules 16, 25, 26 (tests and builds) | pass — throwaway keys, the build image, incremental builds, no route out |

## Open Specification Deviations

*GATE: passes — the 25 rows of `specs/deviations.md` are this feature's own requirements, and this
plan closes every one, FR-012 of `specs/001-links` by its amendment if question 1 is answered yes.*

| Specification | Requirement | What the code does today | Does this plan fix it? |
|---|---|---|---|
| `specs/001-links/spec.md` | FR-001 to FR-014 | egregor has no code yet | yes; FR-012 per question 1 |
| `specs/002-views/spec.md` | FR-001 to FR-011 | egregor has no code yet | yes |

## Standards Deviations Found

None: no clause the design departs from, and no cryptographic implementation in this step.

## Impact on the Living Specification

| Specification | Requirement | Change |
|---|---|---|
| `specs/001-links/spec.md` | FR-001 to FR-011, FR-013, FR-014 | `[pending]` → `[implemented]` |
| `specs/001-links/spec.md` | FR-012, SC-001, User Story 1 | if question 1 is answered yes: lynx's adapter leaves for lynx's workspace; FR-012 becomes the interface lynx's adapter implements, and its proof over lynx moves to lynx's specification 014 |
| `specs/002-views/spec.md` | FR-001 to FR-011 | `[pending]` → `[implemented]` |
| constitution | Principle III | if question 1 is answered yes: lynx's adapter is lynx's, over egregor's interface (a MINOR amendment) |

## Project Structure

### Documents of this feature

```text
specs/001-links/
├── spec.md
├── checklists/requirements.md
├── plan.md              # This file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── api.md           # The public interface, the adapter interface among it
│   └── wire.md          # The protocol, version 1
├── tasks.md             # Phase 2 (/speckit-tasks)
└── features/001-links-and-views/   # where the six above move when the work closes
```

### Source code

```text
Cargo.toml                               # the workspace: one member, edition 2024, Rust 1.97
crates/egregor/Cargo.toml
crates/egregor/src/lib.rs                # the public surface, and nothing else
crates/egregor/src/contract.rs           # 001: capabilities, addresses, events, the adapter interface
crates/egregor/src/wire.rs               # 001: the messages and their encoding
crates/egregor/src/core/mod.rs           # 001: one group's state machine
crates/egregor/src/core/links.rs         # 001: links, the hello, one link per member, bounds
crates/egregor/src/views.rs              # 002: the active view and the reserve
crates/egregor/src/random.rs             # the randomness interface and the system's
crates/egregor/src/sim/mod.rs            # 001 FR-011: the simulated network
crates/egregor/src/runtime.rs            # the driver on tokio
crates/egregor/tests/groups.rs           # the success criteria on simulated groups
tests/spec_format.rs                     # moves into the crate's tests
tests/contracts/cargo-deps.sh            # new
tests/contracts/wrapped-libraries.sh     # new
docs/contract.md · docs/wire.md · docs/core.md · docs/views.md · docs/random.md · docs/sim.md
docs/runtime.md · docs/organization.md
```

**Structure decision**: one crate, one module per concern, each with its document (R2). `core` and
`views` import no I/O; `runtime` alone names tokio, `random` alone getrandom.

## Complexity Tracking

No violation to justify.

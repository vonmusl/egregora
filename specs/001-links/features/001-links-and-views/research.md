# Research: Links and Views

**Feature**: `feature/001-links-and-views` · **Plan**: [plan.md](plan.md)

Each decision answers a question of the plan's questionnaire, with why, and what else was weighed.
Where cygnus has already decided the same question, egregora follows it ([LIT-CYGNUS]).

---

## R1 — Where cygnus's adapter can live

- **Finding**: cygnus's adapter needs `cygnus-core`: its admitted connections and its dial. When this
  plan was written, `cygnus-core` built only against cygnus's patched iroh, applied with
  `[patch.crates-io]` in cygnus's own workspace — a patch that takes effect only there. A `cygnus-core`
  taken from crates.io would have built against iroh as released, and failed; egregora takes nothing
  from a git URL or a path outside its repository (Principle XIV).
- **Decision** (maintainer, 2026-12-16 — question 1): the adapter lives in egregora, as Principle III
  says. The network layer drops its iroh patches and builds on iroh as released, and — renamed from
  lynx to cygnus, `lynx-core` being another project's on crates.io — publishes its core as
  `cygnus-core`. egregora's
  adapter, a module behind the feature `cygnus` (on by default, opt-out), takes `cygnus-core` from
  crates.io and implements the adapter interface (FR-004); `cygnus-core` depends on nothing of
  egregora's.
- **Alternatives**: the adapter in cygnus's workspace, over egregora from crates.io — proposed, and
  declined by the maintainer; an iroh adapter in egregora that cygnus feeds — `cygnus-core` hands its own
  connection type, not iroh's; a git dependency — forbidden in both repositories.
- **Since**: cygnus dropped its patches and builds on iroh as released (2026-12-16); what is left is
  publishing `cygnus-core`.
- **Consequence**: the adapter's tasks wait for `cygnus-core` on crates.io; FR-012 and SC-001 stay
  pending until then, and nothing else of step 0.1 waits for them.

## R2 — One crate, modules inside

- **Decision**: a Cargo workspace with one crate, `crates/egregora`. Modules: `contract` (capabilities,
  addresses, link events and actions, the adapter interface), `wire` (messages and their encoding),
  `core` (one group's state machine: links, hello, bounds, views), `views` (the active view and the
  reserve), `random` (the randomness interface and the system's), `sim` (the simulated network),
  `runtime` (the driver on tokio). Features: `tokio` (the driver), `os-random` (randomness from the
  operating system) and `cygnus` (the adapter over cygnus's connections, R1), on by default; `sim`
  always built, for applications test on it too.
- **Why**: cygnus's own shape — one crate, features for what can be turned off.

## R3 — A core with no input or output

- **Decision**: `core::Group` is one group's state machine. Inputs: a link opened (its peer's proven
  key, its address, the capabilities), a message on a link, a link closed with its reason, a dial that
  failed, a timer that fired, the time — monotonic milliseconds —, and the application's calls (join
  through contacts, leave, subscribe). Outputs: messages to send on a link, addresses to dial, links to
  close with a reason, timers to set, and events for the application. A host in several groups runs
  one `Group` per group (FR-013).
- **Timers**: only where no event exists (Principle XVI) — the hello's deadline, the deadline of an
  answer to a neighbour request (R12), and the wait before dialing a member again. Each is an output, "fire at this instant", that the driver or the simulation
  carries out.
- **Why**: the constitution forbids the core input or output; a state machine is what the simulation
  can run a thousand of, deterministically.

## R4 — Randomness

- **Decision**: the core draws from a `Random` interface given when a group starts, as cygnus's
  `cygnus-core` does. `OsRandom` (feature `os-random`, `getrandom` 0.4 — cygnus's) draws from the operating
  system; the simulation gives a seeded generator of its own (xoshiro256\*\*), so a seed gives the same
  run.
- **Why**: a predictable draw — always the first of a list — can be steered by whoever knows the rule,
  and makes members that start together after a power cut all choose alike.

## R5 — The wire: typed messages, our own encoding

- **Decision**: every message is a value of an enum `wire::Message`, with egregora's protocol version,
  encoded as a definite CBOR array (RFC 8949 §4.2.1) by egregora's own code for the one subset it uses:
  unsigned integers, byte strings and arrays. The decoder refuses any non-shortest head, indefinite
  length, other major type, wrong count or trailing byte, and is never handed more than 64 KiB.
- **Messages of 0.1**: `Hello { group, versions }`, `Join { member }`, `ForwardJoin { member, ttl }`,
  `Neighbour { priority }`, `NeighbourAnswer { accepted }`, `Disconnect { stay_in_reserve }`, `Goodbye`.
  A member is its key and its address.
- **Why**: Principle XII asks for typed messages and one byte string per value; the subset is small
  enough to read whole, and no package's decoder refuses non-canonical input by itself. merkv makes the
  same choice for its entries.

## R6 — The adapter interface and the driver

- **Decision**: `contract::Adapter` declares the adapter's capabilities, dials an address, sends a
  message on a link, and closes a link; it reports what happens through a bounded channel of
  `contract::LinkEvent` the driver reads. `runtime` (feature `tokio`) runs one task per host that owns
  its core — a `core::Router` holding every group the host joined —, feeds it the adapter's events and
  the timers' firings (`tokio::time`), and carries out its outputs. Before the host starts, the driver checks the adapter's capabilities against *The contract*
  and refuses one that lacks a required capability, naming each (FR-002). The channel holds 128
  events; a full one makes the adapter wait, so a burst slows the network layer rather than growing
  a queue.
- **Why**: the interface is what cygnus's adapter will implement (R1); a channel of events keeps the
  adapter's tasks apart from the core's.
- **Alternatives**: callbacks into the core — the core would run on the adapter's tasks. One task per
  group, as first planned: links are the host's, and an inbound link belongs to no group until its
  hello names one, so the lobby where it waits would have been shared between tasks; one task per host
  keeps it, and the dials each group asked for, with one owner and no lock (changed at implementation).

## R7 — The simulated network

- **Decision**: `sim::Network` is a discrete-event simulation: a queue of events by simulated time and
  then by order of insertion; every member a `core::Router` with its groups; links with a delay the test sets, cut and
  partitions applied as events; each capability declared or withheld per network; one seeded generator
  for every draw — the network's and every member's. It never reads a clock and never spawns a task.
  It keeps the contract: a link names its peer's key, delivers whole messages in order, and reports
  opening and closing with the reason.
- **Why**: FR-011 and SC-002 ask for the same run from the same seed; a thousand members for ten
  simulated minutes in under a minute on a small board (SC-004) needs no threads and no clock.

## R8 — Bounds that need no timer

- **Decision**: a link's rate (64 messages a second, bursts of 64) is a token bucket refilled from the
  time each message brings in, not from a timer; a message's size is checked from its length, before a
  byte of it is decoded.

## R9 — The views, as 002-views specifies them

- **Decision**: 8 neighbours and 32 in reserve by default; joins by random walks of 6 and 3 hops;
  a request with high priority only while the active view is empty and no other request of the member
  awaits an answer; the reserve dialed while the active view has room, each member after its wait — 1 s,
  doubling to 60 s, dropped after 5 failures in a row; nothing sent on a timer.

## R10 — Dependencies

| Crate | For | Reason | Audit |
|---|---|---|---|
| `tokio` 1.48 (`rt`, `sync`, `time`, `macros`), feature `tokio` | the driver | simplicity; cygnus's runtime | — |
| `getrandom` 0.4, feature `os-random` | randomness from the system | reliability; cygnus's | — |
| `thiserror` 2 | every module's errors | simplicity; cygnus's | — |
| `cygnus-core`, feature `cygnus` | the adapter over cygnus's admitted connections (R1) | the default network layer (Principle III) | its own constitution's |

No cryptography in this step: the network layer proves keys and encrypts links; egregora's own
signatures arrive with step 0.2.

## R11 — Tests and contracts

- Every scenario of both domains runs on the simulated network, from seeds the tests name.
- The contracts `cargo-deps.sh` (the closed list above, and a ceiling on locked packages, measured
  after the first build) and `wrapped-libraries.sh` (tokio named only in `runtime`, getrandom only in
  `random`), ported from cygnus.

## R12 — What the specifications left open

Three gaps found while breaking the work into tasks, answered from the designs the maintainer pointed to
(plan, *Questionnaire*), and written into the requirements while they are still pending:

- **A member that dials again** (`specs/001-links` FR-007). "Keep the link the greater key dialed"
  decides two members that dialed each other at once, but not one member that dialed twice — after a
  restart, or after its side of a link died first. Such a member dials no one it already reaches, so
  its older link is one it no longer holds: the newer is kept. Without this, a member that restarts is
  refused as a duplicate until the network layer notices the old link is gone.
- **A request that is never answered** (`specs/002-views` FR-004). A peer that never answers gives no
  event, as one that never says hello: the request takes the hello's 5 s, then counts as refused, and
  the next member of the reserve is asked.
- **How many links a group holds** (`specs/001-links` FR-010). Active views hold at most 16, and a
  few more are in the middle of a step; every other link is a peer making a member do work. 64 links
  at once per group, the link over it closed and counted.

## R13 — What the scenarios measured

The join and the repair as first written met their requirements' letter but not their success
criteria; the scenarios measured both, and the requirements were amended while still pending
(`specs/002-views` FR-001 to FR-004, the edge cases, [contracts/wire.md](contracts/wire.md)).

- **The join** (SC-001: a member joining a group of a hundred through one contact holds a full active
  view within two simulated seconds). With one walk to each of the contact's other neighbours, ending
  at the walk's last hop and stopping at a member that already held the joiner, 10 joiners of 40 seeds
  were short at two seconds; settled groups were 85 to 96 % full, the fewest neighbours any member held
  was 2, and the joiner's reserve stayed empty. Four changes, each measured on the same 40 seeds:
  one walk fewer than the active view holds, spread in turn; a walk never sent back to the joiner, and
  passed on by a member that already holds it; a walk that ends with one hop or none left, the spare
  hop paying for a member that already held the joiner; and a member dropped to make room handed the
  new neighbour's walk at its end. Then no joiner was short, settled groups were 93 to 100 % full, the
  fewest neighbours was 6, and the joiner's reserve held 4 to 7.
- **The repair** (SC-004 of 002: a member that loses neighbours holds a full active view again within
  two simulated seconds). Asking the reserve at random, one seed of 7 left a member at 7 neighbours of
  8: its reserve members were full and refused low priority, while the two cut neighbours — the only
  members sure to have room, having just lost a neighbour each — waited their turn. Asking the lost
  neighbours first, the scenario holds on all 30 seeds tried.
- **Scale** (`specs/001-links` SC-004): a thousand members for ten simulated minutes, 50 crashes and
  50 joins, take 3.9 s on a Raspberry Pi 4, release profile, one thread — 335 543 messages.

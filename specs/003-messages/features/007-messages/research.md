# Research: Messages

**Feature**: `feature/007-messages` · **Plan**: [plan.md](plan.md)

Each decision answers a question of the plan's questionnaire, or one the specification leaves to the
design, with why, and what else was weighed. The tree follows Leitão, Pereira and Rodrigues' epidemic
broadcast trees ([LIT-PLUMTREE]), with the changes this step makes to them named where they are made;
the window follows ESP's anti-replay window ([RFC-4303] §3.4.3).

---

## R1 — Where messages live

- **Decision**: a new module, `messages/`, pure — no clock read, no input or output, no task —, one
  `Messages` per group beside its views, inside the core's `Group`. Its files: `window.rs` (the names an
  origin sent, R2), `signed.rs` (the signed encoding and its check, R3), `tree.rs` (the tree of each
  origin and the waits, R9–R11), `limits.rs` (the limits of a group, R15), `mod.rs` (what ties them:
  publishing, receiving, the judge, credentials, held messages, events). The wire's new messages are in
  `wire.rs` (R8); the hop pair and the lane of each link in `core/links.rs` (R7, R12).
- **Why**: the views and the messages share a group's links and neighbours, and nothing else; the
  core already runs one state machine per group, called with the time, the randomness and where the
  actions go (`Ctx`). The tree is a state machine of its own, tested alone, as the views are.
- **Alternatives**: one tree for the whole host, every group's origins in it — declined: every bound
  would then be shared between groups, and a group could starve another (Principle IX).

## R2 — Names, and each message applied once

- **Decision**: a message's name is its origin's key, its incarnation and its sequence, counted from 1
  in each incarnation, per group. Each group keeps, per origin, a window: the greatest incarnation
  heard, the greatest sequence applied in it, and which of the 1024 sequences behind it were applied,
  as 16 words of 64 bits. A greater incarnation starts a new window; a lower one is refused; a
  sequence 0, one already applied, one 1024 or more behind the top, and one of the member itself are
  refused, each counted by its reason. A window is checked before the signature — what it refuses
  costs no signature check — and marked only after the signature checked and the judge took the
  origin (FR-006): a forged copy under a genuine name marks nothing. At most 8192 origins per group:
  a window is never forgotten while the group is joined, since forgetting one would let its messages
  be applied again; a new origin past the bound is refused, counted (FR-016).
- **Why**: a bitmap behind a sliding top tells a repeat from a late first copy in constant time and
  memory ([RFC-4303] §3.4.3), whatever order the tree's paths deliver in.
- **Alternatives**: a set of names per origin, which grows with every message; a window keyed by time,
  which the core cannot read (Principle XVI) — declined.

## R3 — The signature

- **Decision**: Ed25519 without prehash ([RFC-8032] §5.1.6) over `egregora message v1` followed by
  the canonical encoding — egregora's own CBOR subset — of the array `[group, origin, incarnation,
  sequence, content name, body]`, an empty content name meaning none. The context string never
  travels: the bytes signed are not the bytes sent, so a signature made here passes for nothing else
  egregora or another protocol signs. Checked with `ed25519-dalek`'s strict verification ([RFC-8032]
  §5.1.7: a key or a signature that is not canonical, or of small order, refused); an origin's key is
  decompressed once and kept with its window.
- **Why**: the maintainer's choice (2026-12-27): ed25519-dalek, verified strictly, as merkv and cygnus
  do (constitution 2.0.0, Principle XI). The crate is in the lock already, through `cygnus-core`: it
  becomes a direct dependency of egregora with no default feature, and no package is added. Its audit
  (Quarkslab, 2019, of the dalek crates) predates its current major version — written in
  `specs/standards.md` (`LIT-ED25519-DALEK`).
- **Order of the checks**: size and encoding (the wire), the window (R2), the signature, the judge (R5),
  then the window is marked and the tree takes the message (R9).

## R4 — The signer

- **Decision**: a trait, `Signer` — the member's key, and a signature of 64 bytes over the bytes it is
  given —, which the application implements over its own key and hands to `Host::start` with the
  member's incarnation. The driver holds it as a generic, resolved when the program is built
  (Principle XVIII). At the start, egregora has the signer sign a probe and checks the signature
  against the member's key: a signer that does not sign with Ed25519 under that key is refused, naming
  why (Principle II).
- **Why**: egregora makes no key and holds none (hard rule 4); a key in a secure element, a file or a
  test is the application's. The probe proves both the algorithm and the key before any message goes
  out signed by it.
- **Alternatives**: a key's secret bytes handed to egregora — declined: egregora would hold a secret it
  does not need; a trait object — declined: the signer is chosen when the program is built.

## R5 — The judge

- **Decision**: a trait, `Judge`, answering for a member's key and the credential its messages carry
  (R6): `Verdict::Member`, `Verdict::NotMember` or `Verdict::Hold`. Given per group when it is joined,
  as a trait object: a group is joined while the program runs, so its judge is chosen then (Principle
  XVIII, "dynamic only where the choice comes at run time"). The verdict for an origin is kept with its
  window and asked again only when the origin's credential changes, or when the application calls
  `Group::judge_again` — when its lists, its table or its rules changed —, which also judges again
  every held message. So the judge is asked once per origin and change, never per message.
- **Held messages**: a message whose origin is held waits, checked, not applied and not relayed — its
  window unmarked — at most 1024 and 1 MiB per group, the oldest dropped and counted. A second copy of
  a held message is dropped as a repeat of it. When it is taken, it is applied as if it had just come,
  from the neighbour that sent it when that neighbour is still one.
- **Why**: with cygnus, whether a key is a member is a question its access rules and chains answer
  (constitution IV); an answer that waits for a record the member has not yet got is a hold, not a no.

## R6 — Credentials, once per link

- **Decision**: the member's credential is bytes in its group's configuration, at most 16 KiB, changed
  while the group runs by `Group::credential`. A member carries an origin's credential — its own, or one
  it received — on a neighbour's link in a message of its own, type 7, before the first message of
  that origin it passes on that link, and again only when the credential changed. Each origin's entry
  holds the credential and a mask of the neighbours it went to, cleared for a neighbour that leaves.
  The receiver keeps the newest credential of each origin in the origin's entry, within 4 MiB per
  group; one past the bound is refused and counted, and that origin is judged with no credential. A
  credential that differs from the one held makes the origin's verdict be asked again.
- **Why**: the maintainer's answer to Q2 (2026-12-27): a member never seen is judged at once, from what
  travelled with its message, without asking anyone; and a credential crosses each link once per
  origin, not with every message.
- **With cygnus**: the credential is the member's signed record, which names the chain that admits its
  links; the application's judge takes the record into cygnus's members' table and answers from it.

## R7 — The hop pair

- **Decision** (`specs/001-links` FR-015): every message after the hello carries, after its type and
  version, the sender's incarnation and a count that is one for the whole host, starting at 1 and
  growing by one with every message the host sends on any link. The receiver keeps, per link, the last
  pair, and, per member, the greatest incarnation heard on any link, for at most 8192 members — past
  that, the member heard from longest ago with no open link is forgotten. A zero, an incarnation below
  the greatest heard from that member, or a count that does not grow at the same incarnation closes
  the link as `Malformed`, naming the hop. A greater incarnation than a neighbour's last tells its
  trees it restarted (R9).
- **Why**: a link generation that outlives a restart cannot deliver an older incarnation's messages
  after a newer one; and the trees learn a neighbour restarted without a message of their own.

## R8 — The wire, version 2

- **Decision**: version 2 replaces version 1, which no member runs (maintainer, Q7, 2026-12-27): a
  hello names `[2]`, and a peer that names only 1 has no version in common. Every message after the
  hello is `[type, version, incarnation, count, …]`. Types 1 to 6 keep their items; types 7 to 13 are
  new: credential, message, names, want, prune, gone, direct (contract:
  [contracts/wire.md](contracts/wire.md)). The rate of 64 messages a second limits types 1 to 6 alone
  (`specs/001-links` FR-010, Q6): the others cross every link for the whole group and are bounded by
  the waits, windows and lanes of 003.
- **Why**: one encoding, one strict decoder (constitution, Principle XIV; Q7); every new message is a
  small array of fields the decoder bounds before any state is touched.

## R9 — The tree of each origin

- **Decision**: a group's tree holds up to 16 neighbour slots — the active view's largest size — and,
  per origin, a mask of the eager ones (16 bits), the parent that last pushed a new body, and at most
  one trial. An origin's tree starts with every neighbour eager; a neighbour taken becomes eager in
  every tree; a neighbour dropped is nobody's parent or trial and no wait's carrier. A body applied goes
  eagerly to the eager neighbours that can take it eagerly (R10) and as a name to the others, never to
  the neighbour it came from nor to one known to hold it — one that announced it. A copy that arrives
  again prunes its link from that origin's tree alone, and the pruned end hears `prune`. The trees are
  kept for at most 8192 origins, the oldest one that holds no body and no wait forgotten first: a
  forgotten tree starts again with every neighbour eager.
- **Trial**: a request for a missing body asks to graft the link it goes on; it becomes the origin's
  one trial, eager provisionally, confirmed only by the body that link sends; a body from another path
  first, or no answer, cancels it, and the candidate hears `prune`.
- **Restarts**: a neighbour's greater incarnation (R7) ends the waits for its older incarnations'
  messages and, after a restart, every trial on it and what it was known to hold.
- **Why**: [LIT-PLUMTREE] keeps one tree per group; with one tree per origin, each origin's bodies take
  the shortest path from it, and a duplicate prunes only that origin's edge. The trial keeps a graft
  from replacing a parent that still delivers.

## R10 — What goes eagerly, and the names

- **Decision**: a body goes eagerly on a link only when it is under 16 KiB on a direct path, and never
  on a relayed one, both set per group; a link whose class the network layer does not give is direct
  (maintainer, Q8). Otherwise the link hears the name. Names wait in the neighbour's lane (R12) and
  are framed when the lane is handed over — at the end of each turn of the core, or when a full link
  can take more —, at most 64 names and 16 KiB a frame; consecutive sequences of one origin's
  incarnation travel as one range, at most 1024 long; a content name travels alone. A frame that would
  open more waits than the bounds is refused whole and counted, before any name in it is looked at.
- **Why**: a relayed path costs every byte twice; a large body pushed to a neighbour that already got
  it is waste a name avoids. Framing at the end of a turn batches what arrived at once, with no timer.

## R11 — Repair, and the one timer

- **Decision**: a wait asks at once — the cheapest announcer first — when no eager neighbour can still
  push the body (the announcer is the parent, the parent's link ended, or no other eager neighbour's
  link is up), and when the link it depends on closes; otherwise at its safety deadline, 8 times the
  announcer's round-trip time, between 50 ms and 1 s, or 1 s with none measured. The cheapest
  announcer: a link not known to be closed first, then direct before relayed, then the shorter round
  trip, then the smaller key. Each announcer is asked at most once each time it names the body
  (R19); when none is left, the application hears the message is lost. A member asked for a body it no longer keeps answers `gone`
  with its name, and the asker asks the next one at once.
- **The timer**: one per group, `TimerKind::Spread`, armed at the earliest deadline of its waits, and
  asked again only when the earliest deadline moves earlier; when it fires, the waits whose deadlines
  passed are expired, and the next deadline armed. The bodies kept (FR-012: 4096, 4 MiB, 60 s) are
  trimmed when a body is kept and when the timer fires, never by a timer of their own (maintainer, Q6).
- **Why**: Principle XVI — a wait is repaired by the event that dooms it; the deadline is the one timer,
  for the case where no event exists.

## R12 — A link that can take no more (`specs/001-links` FR-016)

- **Decision**: an adapter's refusal says whether the link is full (`SendError::full`, which gives the
  message back, so the driver keeps no copy of what it sends in case of a refusal); a full link
  stays open, and the adapter reports `LinkEvent::Ready` once, when it can take more. The core keeps,
  per link, a lane: what waits while the link is full, in order, at most 256 messages and 256 KiB, and
  the names of 003 waiting to be framed. When a message does not fit: a body is replaced by its name; a
  name past the names' bound (256, 64 KiB per neighbour) is dropped and counted — another neighbour
  that holds the body announces it too —; anything else closes the link as stuck, naming what
  waited. `Ready` hands the lane over, in order, until the link refuses again. cygnus's adapter refuses
  as full past its queue (64 messages, 256 KiB) and reports `Ready` when its queue has drained to half;
  the simulated network never fills.
- **Why**: a burst of messages — a hundred writes of a replica at once — would otherwise close every
  link it crosses. The bound stays per link; nothing grows without one (Principle IX).
- **Scope**: this is not step 0.5's delivery classes, their priorities or their queues: one lane per
  link, in order.

## R13 — Content names

- **Decision**: a message's content name, 1 to 64 bytes, is signed with it; its announcement is the
  content name alone (not a range). A member remembers the content names it applied, at most 8192 per
  group, the oldest forgotten first; a message whose content name is remembered is not asked for, nor
  applied, nor passed on — its window is still marked, so a repeat is refused —, and a wait for the
  same content from another origin is settled by the first body applied.
- **Why**: content a replica copies in from elsewhere is published by every member that copies it; the
  group carries it once.

## R14 — A body to one neighbour

- **Decision**: type 13 carries a body, at most the bound of a body, on one neighbour's link, never
  passed on and not signed: the link proved its sender, and the hop pair orders it (maintainer, Q4;
  constitution 2.0.0, Principle IV). The application hears it with the sender's key. Sending to a
  member that is not a neighbour, or over the bound, is refused at once, naming why; a link that
  closes with the body waiting loses it, as a link loses anything.
- **Why**: two neighbours bringing their replicas in step talk to each other alone.

## R15 — Limits per group

- **Decision**: `Config` gains `messages: Limits`, every limit of 003's table with its default; the
  group's configuration is validated whole when it is joined, a value outside its range refused by
  naming the option, the value and the range (FR-017). The fixed ones — the window's 1024 sequences, a
  content name's 64 bytes, a frame's 64 names and 16 KiB, the announcers' slots — are what every member
  of a group must apply alike, and are constants.
- **Why**: a small board and a server run the same protocol with other budgets (constitution XVII,
  "tuned both ways").

## R16 — What the application hears

- **Decision**: `GroupEvent` gains `Message { origin, name, content, body }`, `Direct { from, body }`
  and `Lost { origin, name }`; a body is shared (`Arc<[u8]>`), so every subscriber gets it without a
  copy (Principle XVIII). `Counts` gains a count per refusal reason. `Group` gains `publish`, `send`,
  `credential` and `judge_again`; `Host::start` takes the signer and the incarnation, and `Host::join`
  the judge (contract: [contracts/api.md](contracts/api.md)).
- **Why**: one subscription per group already tells the application everything, in order.

## R17 — The simulation

- **Decision**: every simulated member gets an Ed25519 key drawn from the network's seeded generator,
  and a signer over it in test code; its judge takes every member unless the test says otherwise. The
  dalek crates build at the optimisation of a release in every profile (`[profile.dev.package]`), so a
  thousand members checking a hundred messages runs in seconds. SC-001 to SC-004 are scenarios of the
  test `groups` over the simulated network, each with its seed.
- **Why**: one seed, one run (Principle XVI); a signature checked in the simulation is a real one.

## R18 — What SC-005 measures

- **Decision**: a timed test, ignored in the parallel run and run alone afterwards, as cygnus does: one
  member with eight neighbours, on the simulated network, receives a thousand signed messages of 1 KiB
  from one neighbour and passes each on to the seven others; it measures the core's time — checks,
  window, judge, tree and encoding —, in release, on the reference board.
- **Why**: what a member costs is the core's work; the network's is the adapter's and the medium's.

## R19 — Requests in flight, and a body named back (found while implementing)

- **Found**: a thousand bodies published at once over cygnus closed the link as stuck. The publisher's
  lane (R12) turned the bodies past its bound into names; the receiver's waits for them all fell due
  at once, and the one timer sent several hundred requests in one batch, past the lane's 256 messages.
  And a request answered while the answerer's lane is still full gets its body turned into a name
  again, which the asker took for nothing and, with that one announcer, lost the message.
- **Decision**: at most 32 requests (*Limits*, 1 to 128) are in flight to one neighbour. A wait whose
  announcers have no room is stalled on the cheapest, its deadline disarmed, and asked at once when a
  request to that neighbour ends — a body that came, `gone`, a deadline that moved the request on, its
  link closing — or when a new announcer names the body. An announcer that names a body again after it
  was asked may be asked again, at the next deadline, after the announcers asked less often.
- **Why**: Principle XVI — the end of a request is the event that frees its room, so no timer polls
  for room; the window keeps what one neighbour is asked within what its lane can answer, at link
  speed. A neighbour that names a body back can hold a wait only while no other announcer is left,
  each round costing it a name for the asker's request.
- **Not taken**: requests merged into frames like names (the answers would still overflow the lane);
  a lane with no bound for requests (Principle IX).

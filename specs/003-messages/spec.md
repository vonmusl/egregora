# Specification: Messages

**Domain**: `003-messages`

## Purpose and Scope

A member publishes a message once, to its group, and the message **reaches every member the group's
links reach, its body crossing each link once**, and each member applying it once however many paths
bring it. Its body travels eagerly along a tree of its own origin; every other neighbour hears only its
name, and asks for the body when the tree fails it ([LIT-PLUMTREE]). Every message is **signed by the
member that publishes it and checked — the signature, whether its origin is a member, and the
application's own check of the message — before any member acts on it or passes it on**; once the check
takes it, the member passes it on and hands it to the application at once, side by side, neither waiting
for the other. A body that does not come is asked for when an event says it will not — the link it was
expected on ends, no neighbour is left to push it —, and otherwise when a safety deadline drawn from the
link's round-trip time runs out: the one timer of this domain. A member can also hand a body to one
neighbour alone, which goes no farther than their link.

**In scope**: publishing; signing and checking a message; the judge of origins and its verdicts; the
application's check of every message and its answers; the bound of a body the application declares;
naming a message and applying it once; the tree of each origin; announcing names; content names that
stay the same across origins; asking for a missing body, and telling the application of one that is
lost; the bodies kept to answer; what a path's class lets travel eagerly; a body to one neighbour; what
the application hears; the bounds and the parameters of each group.

**Out of scope**: links, the hello, the numbering of every message on a link and the contract
(`specs/001-links`); how what a member sends waits and travels — the delivery classes, a stream per
body, the budgets, datagrams — (`specs/004-delivery`); the neighbours and the reserve
(`specs/002-views`); watching who is alive, finding members by a beacon, trees that prefer the cheaper
path and a split group that heals, which later domains specify. A member that was away is not given the
messages published while it was: bringing a replica up to date is the application's, over the links and
events this domain and `specs/002-views` give it.

## Normative References

| ID | What it governs in this domain |
|---|---|
| `LIT-PLUMTREE` | The tree of each origin: bodies pushed eagerly, names announced lazily, pruning, grafting, repair |
| `RFC-8032` | Ed25519: the signature of every message and its strict check |
| `RFC-4303` | The window of what an origin sent, by which each message is applied once |
| `RFC-9221` | A loss-tolerant message, pushed as a datagram and never resent |
| `LIT-ANTI-ENTROPY` | Why one tree for a whole group is not enough, and why repair follows events |
| `NIST-800-53` | Bounds on what a member can make another hold, error handling |

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A member says something once, and the whole group hears it (Priority: P1)

A member publishes a message to its group. Every member the group's links reach applies it once, and
its body crosses each link once when the group is settled.

**Why this priority**: this is what an overlay is for (constitution, Principle V); everything later —
replicated state, suspicions, commands — travels this way.

**Independent Test**: on the simulated network, form a group of a thousand members; publish from one,
then from several at once; see every member apply each message once, within the time of the success
criteria, and count the bodies each link carried.

**Acceptance Scenarios**:

1. **Given** a settled group, **When** a member publishes a body, **Then** every member applies it
   once, and the application of each hears it with its origin and name
2. **Given** a message that reaches a member by two paths, **When** the second copy arrives, **Then**
   it has no effect, and the link it came on stops pushing that origin's bodies
3. **Given** a member that has published before, **When** it publishes again, **Then** each link
   carries the body at most once

---

### User Story 2 - Only members are heard (Priority: P1)

A message whose signature fails, or whose origin the application's judge refuses, has no effect
anywhere and reaches no neighbour.

**Why this priority**: in an overlay every member is a gate; what one passes on unchecked reaches all
(constitution, Principle IV).

**Independent Test**: on the simulated network, have one member send a message with a broken
signature, one under a key the judge refuses, and one forged under the name of a genuine message
before the genuine one; see none of the bad ones applied or relayed, and the genuine one applied
everywhere.

**Acceptance Scenarios**:

1. **Given** a message whose signature fails, **When** it arrives, **Then** it is dropped and counted,
   and no neighbour receives it
2. **Given** an origin the judge refuses, **When** its message arrives, **Then** it is dropped and
   counted, and no neighbour receives it
3. **Given** a copy with a forged body under the name of a genuine message, **When** the genuine one
   arrives after it, **Then** the genuine one is applied
4. **Given** an origin the judge holds, **When** its message arrives, **Then** it waits, neither
   applied nor relayed, until the application asks for the held messages to be judged again

---

### User Story 3 - A body that does not come is asked for (Priority: P1)

A member hears a message's name and not its body — its parent left, its link broke, the body was too
large to push. It asks a neighbour that announced it, and gets it.

**Why this priority**: a tree breaks wherever the group changes; without repair a member misses what
the group said.

**Independent Test**: on the simulated network, cut the links of a fifth of the members while several
publish; see every member that stays reachable apply every message, and see the requests made when
the link ended, before any deadline.

**Acceptance Scenarios**:

1. **Given** a body announced while the link of the neighbour pushing it is up, **When** that link
   ends, **Then** the member asks another announcer at once
2. **Given** a body announced and not pushed, **When** the safety deadline runs out, **Then** the
   member asks the announcer whose link costs least, and the next one at each later deadline
3. **Given** a body no announcer can give, **When** the last is asked in vain, **Then** the
   application hears the message is lost
4. **Given** a body too large to push on a link's class, **When** it is published, **Then** that link
   carries only its name, and the body is pulled

---

### User Story 4 - A member hands a body to one neighbour (Priority: P2)

A member sends a body to one of its neighbours, which hears it with the sender's key; nobody else
does.

**Why this priority**: what two neighbours trade to bring their replicas in step goes to one of them
only.

**Independent Test**: on the simulated network, send a body from one member to a neighbour; see that
neighbour's application hear it with the sender's key, and no other member hear it.

**Acceptance Scenarios**:

1. **Given** a neighbour, **When** a member sends it a body, **Then** that neighbour's application
   hears the body and the sender's key, and it travels no farther
2. **Given** a member that is not a neighbour, **When** a body is sent to it, **Then** the send is
   refused, saying why

---

### User Story 5 - The same content, said by two members, is carried once (Priority: P3)

Two members publish the same content under the same content name. A member that applied it from one
neither applies it again from the other nor passes it on twice.

**Why this priority**: content that several members carry into a group — a value copied from another
group — would otherwise cross every link once per member that carries it in.

**Independent Test**: on the simulated network, publish the same content name from two members; see
every member apply it once.

**Acceptance Scenarios**:

1. **Given** a content applied under one origin, **When** a message with the same content name comes
   from another, **Then** it is not asked for, applied or passed on again

---

### User Story 6 - The application checks every message before it spreads (Priority: P1)

A member's message can still be one the group must not carry: a stale value, a malformed one, a write
the application's rules refuse. The application's check sees every message before it goes on; a
message it takes is passed on while the application keeps it, neither waiting for the other.

**Why this priority**: only the application knows what its messages mean, and what one member passes
on unchecked reaches all (constitution, Principle IV).

**Independent Test**: on the simulated network, join a group whose check refuses some contents and says
others are already held; publish both kinds and good ones; see the refused and held ones reach no
neighbour and the good ones applied everywhere; and, with an application that takes a long time to keep
each message, see a message cross the group as fast as with one that keeps at once.

**Acceptance Scenarios**:

1. **Given** a message the check refuses, **When** it arrives, **Then** it is dropped and counted,
   never passed on, and not asked for again
2. **Given** a message the check takes, **When** it is taken, **Then** it is passed on and handed to
   the application in the same step
3. **Given** a message whose content the application already holds, **When** it arrives, **Then** it
   is neither handed to the application nor passed on
4. **Given** a group's configuration with no body bound, **When** the application joins, **Then** the
   join is refused, naming the bound

---

### Edge Cases

- A message arrives from an origin the member has never heard of, past the bound of origins → refused
  and counted; the origins already known keep their windows.
- An origin restarts with a greater incarnation → its earlier incarnation's messages still on the way
  are refused, and waits for them end.
- A message arrives far behind the latest of its origin, beyond the window → refused as late, not
  applied twice.
- A neighbour asks for a body this member no longer keeps → it is told at once, and asks the next.
- Every announcer of a body leaves → the body is lost, and the application hears it.
- A neighbour floods names → those past the bound of waits are refused and counted; the waits already
  held go on.
- The judge holds more messages than the bound → the oldest held is dropped and counted.
- The check refuses a message → it is marked applied, so its copies are dropped by the window
  without asking the check again.
- An application that takes long to keep what it was handed → the message has gone on already; the
  group never waits for it.
- A message is published while the member has no neighbour → it is applied by no one else, and its
  publisher is not told otherwise: a message is not stored for members that come later.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001** `[pending]` — The system MUST let the application publish a body to a group it joined: sign it (FR-002), name it by the member's key as its origin, the member's incarnation and the next sequence of that incarnation, counted from 1, carry it to every member the group's links reach (FR-007) in the delivery class the application gives (`specs/004-delivery` FR-001), loss-tolerant when the application marks it so (FR-021), and give the application its name; and refuse, naming why, a body over the group's body bound (FR-020), a group the member left, or a sequence that would pass its largest value.
  - **Standard**: [LIT-PLUMTREE] (clause not verified)
  - **Code**: `crates/egregora/src/messages/mod.rs` · `crates/egregora/src/runtime.rs`
  - **Test**: `crates/egregora/src/messages/tests.rs` · `crates/egregora/src/runtime/tests.rs` · `crates/egregora/tests/groups.rs` · `crates/egregora/src/core/tests.rs`
- **FR-002** `[pending]` — The system MUST sign every message a member publishes in Ed25519 without prehash ([RFC-8032] §5.1.6), under a context of its own that never travels — a signature made for a message never passes for anything else egregora signs —, over one canonical encoding of the group's identifier, the origin's key, the incarnation, the sequence, the content name when one is given, the delivery class and its slot (`specs/004-delivery` FR-001), whether it is loss-tolerant (FR-021) and the body; with the key a signer the application hands in holds, which signs with Ed25519 alone.
  - **Standard**: [RFC-8032] §5.1.6 (clause not verified)
  - **Code**: `crates/egregora/src/messages/signed.rs` · `crates/egregora/src/wire.rs` · `crates/egregora/src/messages/mod.rs`
  - **Test**: `crates/egregora/src/messages/signed.rs` · `crates/egregora/src/wire/tests.rs` · `crates/egregora/src/runtime/tests.rs`
- **FR-003** `[implemented]` — The system MUST check every message's signature strictly — a signature or a key that is not canonical, or of small order, refused ([RFC-8032] §5.1.7) — before it acts on the message or passes it on; and drop, count and never relay a message whose signature fails, including one signed for another group.
  - **Standard**: [RFC-8032] §5.1.7 (clause not verified)
  - **Code**: `crates/egregora/src/messages/signed.rs` · `crates/egregora/src/messages/mod.rs`
  - **Test**: `crates/egregora/src/messages/signed.rs` · `crates/egregora/src/messages/tests.rs` · `crates/egregora/tests/groups.rs`
- **FR-004** `[implemented]` — The system MUST ask the application's judge, before it acts on a message or passes it on, whether its origin is a member of the group, and do as it answers: take a member's message; drop and count the message of one it refuses; and keep the message of one it holds, neither applied nor relayed, within the bound of *Limits* — the oldest dropped and counted past it —, until the application asks for the held messages to be judged again, when each is taken, dropped or held again; the judge's answer for an origin is remembered, and asked again only when the origin's credential changes or the application says its judge changed.
  - **Standard**: —
  - **Code**: `crates/egregora/src/messages/mod.rs`
  - **Test**: `crates/egregora/src/messages/tests.rs` · `crates/egregora/tests/groups.rs`
- **FR-005** `[implemented]` — The system MUST let the application give, with its signer, a credential of its member — bytes its judge reads, with cygnus, the member's signed record, which names the chain admitting its links —; carry an origin's credential with the first message of that origin a member passes on each link, and not again on that link while it is the same; keep the credentials of the origins it heard from within the bound of *Limits*; and give the judge an origin's key with its credential.
  - **Standard**: —
  - **Code**: `crates/egregora/src/messages/mod.rs` · `crates/egregora/src/wire.rs`
  - **Test**: `crates/egregora/src/messages/tests.rs`
- **FR-006** `[pending]` — The system MUST apply each message once, however many paths bring it: keep, per origin, the latest incarnation heard and which of the last sequences of it were applied, within the window of *Limits* ([RFC-4303] §3.4.3); refuse and count, without effect, a message of an earlier incarnation, one already applied, one too far behind the latest to be told from a repeat, one of the member itself, and one from a new origin past the bound of origins; and mark a message applied only after its signature checked, the judge took it and the application's check answered (FR-019), so a copy with a forged body under a genuine name leaves the genuine message to be applied when it comes.
  - **Standard**: [RFC-4303] §3.4.3 (clause not verified)
  - **Code**: `crates/egregora/src/messages/window.rs` · `crates/egregora/src/messages/mod.rs`
  - **Test**: `crates/egregora/src/messages/window/tests.rs` · `crates/egregora/src/messages/tests.rs`
- **FR-007** `[pending]` — The system MUST carry a message's body along a tree of its origin and only its name elsewhere ([LIT-PLUMTREE]): start an origin's tree with every neighbour eager; make a neighbour that joins eager in every origin's tree; pass an applied message on to the eager neighbours (FR-008) and its name to the others, and to an eager neighbour it pushed it to as a datagram (`specs/004-delivery` FR-004), never to the neighbour it came from nor to one known to hold it; and, when a message comes pushed again, or pushed while it is being taken in (`specs/004-delivery` FR-005), have the link it came on stop pushing that origin's messages — that origin alone, every other origin's tree unchanged.
  - **Standard**: [LIT-PLUMTREE] (clause not verified)
  - **Code**: `crates/egregora/src/messages/tree.rs`
  - **Test**: `crates/egregora/src/messages/tree/tests.rs` · `crates/egregora/src/messages/tests.rs` · `crates/egregora/tests/groups.rs`
- **FR-008** `[pending]` — The system MUST push a message on a link only when its body is smaller than the bound *Limits* gives the link's class of path and, over a link that gives datagrams, the whole message fits the largest datagram the path carries at that moment (`specs/004-delivery` FR-005); and send its name otherwise — to an eager neighbour, as one to ask for at once —; taking as direct a link whose class the network layer does not give.
  - **Standard**: [LIT-PLUMTREE] (clause not verified)
  - **Code**: `crates/egregora/src/messages/tree.rs`
  - **Test**: `crates/egregora/src/messages/tree/tests.rs`
- **FR-009** `[implemented]` — The system MUST announce names with no timer of its own: frame the names that wait for a neighbour when its link can take more, at most the names and bytes of one frame in *Limits*, consecutive sequences of one origin's incarnation as one range no longer than the window; never announce a message to a neighbour known to hold it; and bound the names waiting for each neighbour by *Limits*, dropping and counting the oldest past it.
  - **Standard**: [LIT-PLUMTREE] (clause not verified)
  - **Code**: `crates/egregora/src/core/links.rs` · `crates/egregora/src/messages/tree.rs`
  - **Test**: `crates/egregora/src/messages/tree/tests.rs` · `crates/egregora/src/core/tests.rs`
- **FR-010** `[implemented]` — The system MUST let a publisher give a message a content name — at most the bytes of *Limits*, the same for every copy of the same content whoever publishes it —, carry it signed with the message and in its name, and treat a content applied under any origin as held: a copy of it from another origin is not asked for, applied or passed on, while the member remembers the content, within the bound of *Limits*.
  - **Standard**: —
  - **Code**: `crates/egregora/src/messages/mod.rs` · `crates/egregora/src/messages/tree.rs`
  - **Test**: `crates/egregora/src/messages/tree/tests.rs` · `crates/egregora/src/messages/tests.rs` · `crates/egregora/tests/groups.rs`
- **FR-011** `[pending]` — The system MUST ask for a body it was told of and did not get, once its budgets have room for it (`specs/004-delivery` FR-006): at once when the name says to ask for it at once, when no eager neighbour can still push it — the parent's link ended, or no other eager neighbour's link is up — and when the link a wait depends on ends; otherwise — a name that follows a message pushed as a datagram among them — when the safety deadline of *Limits*, drawn from the announcer's round-trip time, runs out. It asks first the announcer whose link costs least — a link not known to be down, then the class of path, then the round-trip time —, then each other announcer at each later deadline, each at most once each time it names the body — one asked less often first —; keeps at most the requests of *Limits* in flight to one neighbour, a wait whose announcers have no room left waiting, with no deadline, until a request to one of them ends or a new announcer names the body, then asked at once; makes the neighbour asked the origin's one trial in the tree, confirmed only by the body it sends; and, when no announcer is left, tells the application the message is lost. A member asked for a body it no longer keeps says so at once, and the asker moves on to the next announcer.
  - **Standard**: [LIT-PLUMTREE] (clause not verified)
  - **Code**: `crates/egregora/src/messages/tree.rs`
  - **Test**: `crates/egregora/src/messages/tree/tests.rs` · `crates/egregora/src/messages/tests.rs` · `crates/egregora/tests/groups.rs` · `crates/egregora/src/cygnus/tests.rs`
- **FR-012** `[implemented]` — The system MUST keep the bodies it applied, to answer those who ask, within the count, bytes and age of *Limits*, the oldest leaving first; and judge a body's age only when an event comes, with no timer of its own.
  - **Standard**: —
  - **Code**: `crates/egregora/src/messages/tree.rs`
  - **Test**: `crates/egregora/src/messages/tree/tests.rs`
- **FR-013** `[implemented]` — The system MUST follow its neighbours in every origin's tree: a neighbour that leaves is no origin's parent or trial any more, and no wait depends on its link; and a neighbour that shows a greater incarnation ends the waits for its earlier incarnations' messages, and, when it restarted, every trial on it and what it was known to hold.
  - **Standard**: [LIT-PLUMTREE] (clause not verified)
  - **Code**: `crates/egregora/src/messages/tree.rs`
  - **Test**: `crates/egregora/src/messages/tree/tests.rs`
- **FR-014** `[pending]` — The system MUST let the application send a body to one neighbour of a group, on their link alone and never passed on, the neighbour's application hearing it with the sender's key as the link proved it; let the application mark such a body as loss-tolerant, which then goes as a datagram when it fits and is never repaired (`specs/004-delivery` FR-009); and refuse, naming why, a body over the group's body bound (FR-020), a member that is not a neighbour, or a link that closed.
  - **Standard**: —
  - **Code**: `crates/egregora/src/messages/mod.rs` · `crates/egregora/src/runtime.rs`
  - **Test**: `crates/egregora/src/messages/tests.rs` · `crates/egregora/tests/groups.rs` · `crates/egregora/src/core/tests.rs`
- **FR-015** `[implemented]` — The system MUST tell the application, through the group's subscription and in the order they happen, each message applied — its origin, name, content name when given and body —, each body a neighbour sent it alone, and each message lost — its origin and name.
  - **Standard**: —
  - **Code**: `crates/egregora/src/messages/mod.rs` · `crates/egregora/src/core/mod.rs`
  - **Test**: `crates/egregora/src/messages/tests.rs` · `crates/egregora/src/runtime/tests.rs` · `crates/egregora/tests/groups.rs`
- **FR-016** `[implemented]` — The system MUST bound everything a member holds for others — origins, waits and the announcers of each, requests in flight to each neighbour, names waiting per neighbour, bodies kept, messages held, credentials, content names — by the table *Limits*; refuse and count what would pass a bound, and never grow past it ([NIST-800-53] SC-5); and give the application the counts of every message dropped or refused and why.
  - **Standard**: [NIST-800-53] SC-5 (clause not verified)
  - **Code**: `crates/egregora/src/messages/limits.rs` · `crates/egregora/src/messages/mod.rs` · `crates/egregora/src/messages/tree.rs` · `crates/egregora/src/core/links.rs`
  - **Test**: `crates/egregora/src/messages/tests.rs` · `crates/egregora/src/messages/tree/tests.rs` · `crates/egregora/src/core/tests.rs`
- **FR-017** `[implemented]` — The system MUST take the bounds and timings of *Limits* per group, from the group's configuration, refusing one outside its range by naming the option, the value and the range.
  - **Standard**: —
  - **Code**: `crates/egregora/src/messages/limits.rs` · `crates/egregora/src/core/mod.rs`
  - **Test**: `crates/egregora/src/messages/limits.rs`
- **FR-018** `[implemented]` — The system MUST report every failure of this domain as a typed error of its module that says the operation — publish, send, judge, check —, the origin or neighbour where known, the cause and the limit involved.
  - **Standard**: —
  - **Code**: `crates/egregora/src/messages/mod.rs` · `crates/egregora/src/runtime.rs`
  - **Test**: `crates/egregora/src/messages/tests.rs` · `crates/egregora/src/runtime/tests.rs` · `crates/egregora/src/core/tests.rs`
- **FR-019** `[pending]` — The system MUST require a check of the application's own for every group the application joins, and give it every message that travels beyond the link it came on, once its signature checked and the judge took its origin — with its origin, the neighbour that brought it, its content name and its body —; and do as it answers: take — mark the message applied, and pass it on (FR-007) and hand it to the application (FR-015) in the same step, neither waiting for the other —; refuse — mark it applied, drop and count it, and never pass it on nor ask for it again —; or already held — mark it applied, and neither hand it to the application nor pass it on.
  - **Standard**: —
  - **Code**: —
  - **Test**: —
- **FR-020** `[pending]` — The system MUST take, when the application joins a group, the bound of a body it declares for that group — required, with no default, from 1 byte to 4 GiB less one —; refuse the join, naming the option, without one, or with budgets (`specs/004-delivery` FR-012) or bytes of bodies kept to answer below it, unless no bodies are kept; refuse, naming why, to publish or send a body over it; and never ask for a body over it (`specs/004-delivery` FR-006), dropping and counting one pushed.
  - **Standard**: [NIST-800-53] SC-5 (clause not verified)
  - **Code**: —
  - **Test**: —
- **FR-021** `[pending]` — The system MUST let the application mark a message it publishes as loss-tolerant, and carry such a message by pushing alone: along its origin's tree, as a datagram where the link gives them (`specs/004-delivery` FR-009), never named, asked for or kept to answer; checked, applied once and handed to the application like any other (FR-006, FR-019); and its loss told by no request, only counted where it is seen.
  - **Standard**: [RFC-9221] §5 (clause not verified)
  - **Code**: —
  - **Test**: —

### Limits

The defaults, each set per group within its range (FR-017).

| Limit | Default | Range |
|---|---|---|
| A body | none: the application declares it when it joins the group (FR-020) | 1 byte to 4 GiB less one |
| A content name | 64 bytes | — |
| Sequences an origin's window remembers | 1024 | — |
| Origins a member keeps a window for | 8192 | 64 to 65536 |
| A body pushed eagerly on a direct path | under 16 KiB | 0 to the bound of a body |
| A body pushed eagerly on a relayed path | none: only its name | 0 to the bound of a body |
| Safety deadline before asking for a body | 8 × the round-trip time, between 50 ms and 1 s; 1 s with none measured | factor 1 to 32, 1 ms to 60 s |
| Announcers remembered per missing body | 8 | 1 to 16 |
| Requests for bodies in flight to one neighbour | 32 | 1 to 128 |
| Bodies waited for at once | 4096, and 1 MiB of names | 64 to 65536; 64 KiB to 64 MiB |
| Names waiting for one neighbour | 256, and 64 KiB | 16 to 4096; 4 KiB to 1 MiB |
| Names in one frame | 64, and 16 KiB | — |
| Bodies kept to answer | 4096, 4 MiB, 60 s | 0 to 65536; 0 to 64 MiB; 1 s to 600 s |
| Messages held by the judge | 1024, and 1 MiB | 0 to 65536; 0 to 64 MiB |
| Credentials kept | one per origin a window is kept for, and 4 MiB | 64 KiB to 64 MiB |
| Content names remembered | 8192 | 0 to 65536 |

### Key Entities

- **Message**: a body a member published to its group, with its name, its content name when it has
  one, and its origin's signature.
- **Name**: the origin's key, the incarnation and the sequence; what a member announces, asks for and
  applies once.
- **Content name**: bytes the publisher gives, the same for the same content whoever publishes it.
- **Window**: what a member remembers of an origin: its latest incarnation and which of the last
  sequences it applied.
- **Tree**: for each origin, the neighbours its bodies are pushed to; the others hear names.
- **Wait**: a body named and not yet received: its announcers, the one asked, its deadline — or the
  neighbour whose room for a request it waits for.
- **Judge**: the application's answer to whether an origin is a member: yes, no, or hold.
- **Check**: the application's answer to whether a message from a member is one the group carries:
  take it, refuse it, or already held.
- **Credential**: bytes the application gives with its signer, which the judge reads.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In a settled simulated group of a thousand members, every member applies a published
  message within two simulated seconds, in 100% of the runs.
- **SC-002**: In a settled simulated group of a thousand members, once an origin has published, each
  of its next hundred messages crosses at most one link per member that applies it, in 95% of those
  messages.
- **SC-003**: In a simulated group of a thousand members where a fifth leave while ten members publish
  ten messages each, every member that stays reachable applies every message whose origin stays, once,
  within five simulated seconds of the churn stopping, in 100% of the runs.
- **SC-004**: A forged copy under the name of a genuine message, delivered first, leaves the genuine
  message applied by every member, in 100% of the runs; and no message whose signature fails or whose
  origin the judge refuses reaches any neighbour.
- **SC-005**: A member on the reference board (Raspberry Pi 4) checks, applies and passes on a thousand
  messages of 1 KiB a second.
- **SC-006**: No message the application's check refuses or says it holds reaches any neighbour, and,
  with an application that takes fifty simulated milliseconds to keep each message it is handed, every
  member of a settled simulated group of a thousand members still applies a published message within
  two simulated seconds, in 100% of the runs.

## Assumptions

- Every link was admitted by the network layer, and the judge answers for every origin; a member the
  judge takes can still publish what it likes, and what a group believes is the application's to judge
  above egregora.
- The application keeps the member's incarnation across starts, greater at each start (as
  `specs/002-views` and the terminology already say); a member that loses it publishes under names its
  peers refuse until its incarnation passes the last they saw.
- A message is not stored for members that come later: a replica that must be complete is brought up
  to date by the application, over a neighbour's link, when a neighbour is taken.
- The application's check answers at once, from what the application holds in memory — with merkv,
  its copy of the collection —, and never waits on a disk or a network; what the application keeps
  on its disk it keeps after the check, while egregora spreads the message.
- Round-trip times and classes of path come from the network layer, when it gives them
  (`specs/001-links`); a link that gives none is direct, with no round-trip time measured.

## Related Documentation

- [`docs/terminology.md`](../../docs/terminology.md) — the words this specification uses: origin,
  incarnation, sequence, tree, eager, lazy, window, judge

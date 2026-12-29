# egregora Constitution

egregora is built from the top down, and every layer answers to the one above it. The **philosophy** is
the root: what egregora believes. The **goals** follow from it: what egregora sets out to do. The **core
principles** follow from both: the constraints egregora imposes on itself to reach its goals without
betraying its beliefs. The specifications under `specs/` follow from the principles, and the code from
the specifications. Every goal names the tenets that motivate it, and every principle the tenets and
goals it serves; a principle that serves none has no place here. Every specification, every plan and
every line of code is checked against what is written here; where a document in `docs/`, a code
comment or a local rule says something else, this constitution prevails.

Standards and references are cited by their identifier in [`specs/standards.md`](../../specs/standards.md).
The name and the words egregora uses are explained in [`docs/terminology.md`](../../docs/terminology.md).

## Philosophy

What egregora believes. The README tells it in prose; these are its tenets. They are cygnus's, carried to
the network a group of machines makes among themselves ([LIT-CYGNUS]).

- **T1 — The group lives on its members' machines.** The network that ties a group of machines
  together is made of their own links, and of nothing parked on someone else's computer — the cloud in
  reverse.
- **T2 — No trusted third party.** No broker, rendezvous server or coordinator stands between two
  members, and who said what is proven by mathematics — a signature by the speaker's own key —, never
  by someone's word.
- **T3 — The group belongs to its owner.** Digital sovereignty: whoever owns a group decides who
  belongs to it and what it carries, and keeps it on their own ground.
- **T4 — Free as in freedom.** The software is free to run, study, change and share, as GNU defines
  free software, under the Mozilla Public License 2.0, and it stays so: a change to one of its files
  stays under that license, while anyone may build on it, in the open or not, linked statically or
  not, on a server or in firmware; and whoever uses it is free to leave, for there is no account to
  close and no service to
  depend on.
- **T5 — No center, no leader.** No hub, no elected master, no quorum to wait for: every member
  carries what it hears, keeps going when it is cut off, and rejoins when it meets the others again.
- **T6 — Small machines count.** The group must hold a small board on a local network as well as a
  server: bounded memory, bounded traffic, links that come and go, and clocks that may never have been
  set.
- **T7 — Simple and layered.** The core holds the mechanisms; which network carries it, how members
  are found and whom to believe are plugged in, and simple things stay simple.
- **T8 — Secure without compromise, and honest.** Every message checked before it is acted on or
  passed on, nothing readable to an outsider, every bound written down, and whatever is not protected
  said out loud, never hidden.

## Goals

What egregora sets out to do, each because of the tenets it names.

- **G1 — Said once, heard by every member.** A message a member publishes once reaches every member
  the group can reach, its body crossing each link once, and what a member missed reaches it when its
  links return. *From T5, T6.*
- **G2 — Members find each other.** On a local network with no setup; elsewhere from the addresses the
  owner gives and the members already known; never through a stranger's server. *From T1, T2, T3.*
- **G3 — Only members are heard.** Every link is admitted by the network layer, and every message's
  author is judged and its signature checked before anyone acts on it or passes it on. *From T2, T3,
  T8.*
- **G4 — The group stays awake.** It knows within seconds who is alive, tells a broken path from a
  dead member, and lets a member wrongly suspected answer for itself. *From T5, T6.*
- **G5 — Any network, any machine.** Any network layer that authenticates and encrypts its links
  carries egregora — cygnus by default —, on a server or on a small board. *From T4, T6, T7.*
- **G6 — A foundation, not a product.** A library of mechanisms with pluggable policies, free
  software, on which others build: merkv replicates over it, cygnus admits into it. *From T4, T7.*
- **G7 — Secure, private and honest by default.** Nothing an outsider can read, not even while
  members find each other; every message checked; every limit written down. *From T8.*

## The Map

Each tenet, the goals it motivates, and the principles that carry it into the specifications.

| Tenet | Goals | Principles |
|---|---|---|
| T1 The group lives on its members' machines | G2 | I, VII, X, XVII |
| T2 No trusted third party | G2, G3 | IV, VII, X |
| T3 The group belongs to its owner | G2, G3 | I, IV, VII, X |
| T4 Free as in freedom | G5, G6 | I, III, XII |
| T5 No center, no leader | G1, G4 | V, VI |
| T6 Small machines count | G1, G4, G5 | III, V, VI, VIII, IX, XIV, XVII, XVIII |
| T7 Simple and layered | G5, G6 | I, III, VII, XII, XIV, XVI, XVIII |
| T8 Secure without compromise, and honest | G3, G7 | II, IV, VII, IX, X, XI, XIII, XIV, XV, XVII, XVIII |

## Core Principles

### I. The Overlay, Only

egregora **builds and keeps the overlay** a group of machines makes over the links its network layer
gives it: it finds members, chooses neighbours, carries messages to every member once, watches who is
alive and offers what it hears to the application. It does nothing else.

- **egregora routes nothing.** Finding the path to an address — direct, relayed, through a hole punched
  in a NAT — is the network layer's; egregora chooses only which neighbours a message goes to.
- **egregora stores nothing.** It keeps in memory what its bounds allow, and persists nothing: the one
  number that must survive a restart — the member's incarnation — is handed to it by the application,
  which keeps it. Replicated state is merkv's ([LIT-MERKV]), or the application's.
- **egregora makes no key.** It signs through a signer the application provides, and encrypts the
  beacon with the key the owner gives; no key is born inside egregora.
- **The core does no input or output.** It takes link events, messages and the time in, and gives
  messages, dial requests and timers out; the adapters do the work of the outside world — the network
  layer's links, the multicast socket of the beacon. Whether the core can run without the standard
  library is decided by its own assessment, and is not promised here.
- **Mechanisms in the library, policies plugged in.** The network layer, the judge of members, the
  ways of discovery and the signer are interfaces the application implements, or defaults egregora
  ships.
- **Configuration is typed.** egregora defines its configuration as structures and receives them
  filled in; it reads no file and no environment of its own.

**Why:** an overlay that also routes, stores and keeps keys grows three more attack surfaces and forces
one answer on every application. The network layer knows its paths, the application knows its keys and
its state.

**From the philosophy** — T1, T3, T4, T7; G5, G6: a library that keeps no key and stores nothing
leaves both with the owner, on the owner's machines (T1, T3); mechanisms in the library and policies
with the application keep egregora a foundation anyone may build on, change or leave (T4, G6); and a
core with no input or output runs wherever its adapters do (T7, G5).

### II. Fail Closed

Facing an ambiguity, the most restrictive default applies. A message whose signature, author or
format does not check is dropped, counted and never passed on. A link that does not offer what the
contract requires is refused (Principle III). A beacon that does not decrypt, whose signature does not
check or that replays an older one is dropped. A configuration that does not validate is refused
whole, saying what is wrong; it is never completed with a guess.

**Why:** the silent error is the most expensive one. A message one member lets through by mistake, an
overlay hands to every other.

**From the philosophy** — T8; G7: security without compromise means an ambiguity never becomes a
message, and honesty means an error says so instead of being covered by a guess.

### III. Any Network Layer, One Contract

egregora runs over **any network layer that keeps one contract** — and over none that does not. Every
network layer is reached through an adapter; the core never names one. cygnus ([LIT-CYGNUS]) is the
default, and its adapter is the first egregora ships; a simulated network, in memory, is the second, and
every protocol of egregora is proven on it.

- **What a link must give, or it is refused:** mutual authentication that names the peer by its
  Ed25519 public key; confidentiality and integrity of everything it carries; reliable, ordered
  delivery of whole messages, both ways; events when it opens and when it closes, with the reason; and
  dialing an address the adapter understands.
- **What a link may give, and what egregora does without it:**
  - independent streams, each opened at its own priority and read as its bytes come, which the
    receiving end can stop ([RFC-9000]) — with them, a body a member asks for comes on a stream of its
    own, stopped once it is no longer needed; without them, it comes on the link's one stream after
    egregora's own messages;
  - flow control the receiving end drives ([RFC-9000]) — with it, a member that reads slower makes the
    sender wait; without it, a link that sends a body it was not asked for is closed;
  - unreliable datagrams, with the largest the path carries now ([RFC-9221]) — with them, a message
    that fits one is pushed as one, and prunes and loss-tolerant messages travel as datagrams; without
    them, all of it goes on the link's stream;
  - a smoothed round-trip time ([RFC-9002]) — without it, egregora measures one from its own messages;
  - the class of the path, direct or relayed — without it, every path costs the same;
  - and the state of the machine's network interfaces — without it, egregora does not freeze its
    watch when the cable is out, and says so.
- **Addresses are opaque.** An address is bytes the adapter wrote and only the adapter reads; egregora
  stores and passes them along, and never parses them.
- **Who may join is the network layer's first.** The link is admitted or refused by the network layer
  — by cygnus's chains, by default —, and egregora never opens a link around it.

**Why:** a group of machines may meet over a VPN, a local network, a radio or a serial line. An overlay
written for one transport is rewritten for the next; one written against a contract is adapted
([LIT-MEMBERLIST], [LIT-LIBP2P]). The contract is also the floor of its security: a link that cannot
say who is on the other end, or cannot keep a secret, never carries the group.

**From the philosophy** — T4, T6, T7; G5, G6: the owner chooses the network, not egregora (T4); small
machines meet over whatever link they have (T6, G5); and one contract between layers keeps each layer
simple and replaceable (T7, G6).

### IV. Only Members Are Heard

Every message that travels beyond the link it was sent on is **signed by the Ed25519 key of the member
that published it** ([RFC-8032]), under a context of its own, over one canonical encoding that names its
group; and every member that receives it checks the signature, **judges the author** — is this key,
with the credential it carries, a member of the group? — and **has the application check the message
itself**, **before it acts on the message, and before it passes it on**. A body handed to one
neighbour, which goes no farther than their link, is proven by the link that carries it.

- **Checked before relayed, always.** No message reaches a neighbour's queue before its signature is
  checked, its author judged and the application's check took it; egregora never relays first and
  checks later.
- **The judge is pluggable.** Whether a key belongs to the group is a question the application
  answers through an interface — yes, no, or hold until it knows —, from the key and the credential the
  author's messages carry once on each link: with cygnus, the member's signed record and the chain that
  admits its links. egregora asks it of every author, not only of the neighbour that delivered the
  message.
- **The application checks what it is given, and no group runs without it.** Joining a group takes a
  check of the application's own: given a message's origin, the neighbour that brought it, its content
  name and its body, it takes the message, refuses it, or says it already holds it. A message the check
  takes is then relayed and handed to the application **at once, side by side**: the application keeps
  it while egregora spreads it, and neither waits for the other.
- **What a member says of itself, only it says.** A member's record, its goodbye and the answer to a
  suspicion against it carry its own signature; a neighbour can carry them, never forge them.

**Why:** in an overlay, every member is a gate. A message one member passes on unchecked reaches all
the others, and a member admitted to the group must still not speak for another. A member's message can
still be one the group must not carry — a stale value, a malformed one, a write the application's rules
refuse —, and only the application can tell; so it is asked before the message travels on. Once it has
said yes, nothing is gained by making the spreading wait for the application's disk, nor the disk for
the spreading.

**From the philosophy** — T2, T3, T8; G3, G7: authorship is proven by a signature, not by trust in
whoever passed the message along (T2); who belongs is the owner's to say (T3, G3); and every member
checks, the strictest default (T8, G7).

### V. Said Once, Heard by All

A message published once **reaches every member the group can reach, crossing each link once**.

- **Few neighbours, many in reserve.** Every member keeps links with a small active view of
  neighbours, chosen by each other, and a larger reserve of addresses to replace one that fails
  ([LIT-HYPARVIEW]).
- **A tree per origin.** A message's body travels eagerly along a tree; every other link hears only
  its name, and asks for the body when the tree fails it ([LIT-PLUMTREE]). Each member that originates
  messages has its own tree, so a tree follows the shape of the group around its own source.
- **Small messages are pushed, large bodies asked for.** A message that fits one datagram, and the
  bound of its path, travels on the tree; a larger body is only named, and asked for by whoever needs
  it, from one neighbour at a time.
- **A body crosses a link once.** A large body comes only to the member that asked for it, from the one
  neighbour it asked; a small message pushed again prunes the link it came on from its origin's tree.
- **Each message is applied once.** A message is named by its origin, the origin's incarnation and a
  sequence; a member keeps, per origin, the latest incarnation and a window of the sequences it has
  applied, and applies nothing twice, however many paths bring it.
- **Repair follows events.** A body that does not arrive is asked for when the link it was expected on
  falls, or when a safety timer drawn from the link's round-trip time runs out — the one timer the
  repair has.
- **The cheaper path first.** When the network layer says what a path costs, the tree prefers a direct
  link to a relayed one, and, between two of a kind, the one with the shorter round trip.

**Why:** flooding every message to every neighbour wastes the links a small machine has least of; a
single tree for the whole group breaks wherever it is far from the source ([LIT-ANTI-ENTROPY]).

**From the philosophy** — T5, T6; G1: with no center to distribute from, every member carries what it
hears (T5), and a body that crosses each link once spends the least of the links small machines have
(T6, G1).

### VI. The Group Stays Awake

egregora **watches who is alive** — the meaning of its name — and tells a path that failed from a
member that died ([LIT-SWIM]).

- **Neighbours watch each other.** Every link carries a heartbeat, its rhythm drawn with a little
  randomness; a few links of each member beat fast, the others slowly, leaning on the fast ones.
- **Silence is not death.** A neighbour gone silent is dialed again before anything is said; only
  then is it suspected, with a signed suspicion that goes to it and to every neighbour at once, and
  every member with a live link to it probes it.
- **A suspected member answers for itself.** It refutes the suspicion with a new incarnation, signed
  by its own key, carried before anything else; a suspicion no one refutes in time becomes a death.
- **A slow member doubts itself first.** A member whose own heartbeats run late grows more patient
  before it accuses another ([LIT-LIFEGUARD]); a member that loses every network interface freezes its
  watch and accuses no one.
- **A member says goodbye.** A member that stops says whether it is leaving or restarting, so the
  others neither wait for it nor mourn it.

**Why:** an overlay that learns of a death only when a connection times out carries messages to the
dead and repairs too late; one that takes every lost packet for a death tears itself apart on a bad
link.

**From the philosophy** — T5, T6; G4: with no center to ask, the members watch each other (T5), and on
the slow, unsteady links of small machines a suspicion must be answerable before it becomes a death
(T6, G4).

### VII. Found Without a Server

Members **find each other without anyone's server**: on a local network by a beacon, elsewhere by the
addresses the owner gives and the members already known. Each way of finding is a discovery the
application plugs in, and egregora ships three: the beacon, seed addresses, and dialing the members the
group already knows.

- **The beacon is minimal.** It says only how to open a link to whoever sent it; whoever hears it and
  does not yet know that member opens a link, after a wait drawn at random, and the network layer's
  admission decides the rest.
- **The beacon keeps quiet when nothing changes.** It is sent on a Trickle timer ([RFC-6206]) —
  often after a change, rarely when every member already knows —, to a multicast group of the local
  network ([RFC-1112], [RFC-4291]).
- **The beacon is sealed.** It is signed with the sender's Ed25519 key, encrypted under the group's
  key, and carries an incarnation and a counter, so a replayed beacon is dropped. The cipher, the key,
  the multicast group, the port and the timer are the owner's to configure, within their bounds; the
  signature is always Ed25519 (Principle XI).
- **A group cut in two finds itself again.** A member that hears a member it does not know answers
  sooner, and the reserve keeps the addresses of the members the group knew, so two halves that can
  reach each other again become one group, with no one to ask.
- **No stranger in the path.** No default names a rendezvous server, a public table or a third party's
  relay; a medium with no local multicast finds members only by what the owner configured.

**Why:** a group that needs a server to find its own members has a center, and a beacon readable on
the wire tells every listener who is in the room.

**From the philosophy** — T1, T2, T3, T7, T8; G2, G7: finding each other with no server keeps the
group on its members' machines, with no third party in the path (T1, T2, G2); the owner decides how
members are found (T3, T7); and a sealed beacon lets no outsider read the room (T8, G7).

### VIII. Commands Before Cargo

Everything egregora carries has a **delivery class**, and the class decides how it waits.

- **Four classes:** commands, which go first and are never dropped; the latest value of something,
  which replaces an older one still waiting; events, sent in the order they were given and never
  dropped; and payload, which yields to the rest.
- **One queue per neighbour and class**, each with a bound in messages and in bytes. A full queue of a
  class that promises delivery makes the sender wait; only a superseded latest value, or a
  loss-tolerant message a link cannot carry, is ever dropped.
- **Each kind of traffic on the primitive that fits it** ([RFC-9308]):
  - egregora's own messages — the hello, the views, names and requests — keep the link's own stream,
    reliable and in order, at the highest priority, many to a write: the repair of the tree never
    loses a word;
  - a message that fits one datagram is pushed as one, several to a datagram, at its class's
    priority; one the network loses is asked for by its name, which follows it on the link's stream;
  - a larger body is never pushed: it is asked for, and comes on a stream of its own at its class's
    priority, read as it comes into room set aside for it — a large body never holds up a command nor
    another body, and no stream is ever left unread;
  - prunes, probes, and what the application marks loss-tolerant travel as datagrams, and are never
    repaired.
- **Over a link with one stream**, egregora orders all of it itself, by the same classes.

**Why:** on a slow link, a command stuck behind a large payload arrives too late to matter; and a queue
with no bound is a memory leak with a network attached. A network layer like QUIC gives three ways to
carry a message, and each fits one kind of traffic: what must arrive, and in order, belongs on one
stream, written in batches, for a stream per small message doubles the packets; what is large and
independent belongs on a stream of its own, which the network layer cuts, resends and paces, and which
its receiver can stop; and what fits one packet and is repaired anyway — by a later message, or by its
name — belongs in a datagram, which no loss of another holds up, which no retransmission delays, and
which costs no stream ([RFC-9221], [RFC-9308]).

**From the philosophy** — T6; G1, G5: small machines on weak links need their urgent messages through
first, and bounded memory while they wait (T6, G1, G5).

### IX. Bounded, for Small Machines

Every input and every collection has a bound: neighbours, reserve, origins tracked, messages waiting,
bytes per queue, the beacons heard per sender and per second, the members a suspicion is sent to.

- **No message has a size egregora fixes for all.** Each type of message is bounded by its own fields
  — so many names, a credential of so many bytes —, and a body by the bound the application declares
  when it joins a group, for the messages it carries there.
- **What a member holds while it receives is bounded by budgets**, in bytes, per link and per group: a
  member asks for a body only when its budget has room, sets its length aside, and reads it as it
  comes, so a network layer with flow control makes the sender wait instead of the member holding more
  ([RFC-9000]); a body larger than the whole budget is never asked for. A datagram is held only by the
  network layer's own bounded buffer, which drops what overflows it; a message dropped so is asked for
  by its name.
- **Each bound and each budget is written down with its default**, tuned both ways (Principle XVII),
  and the design never assumes a server's memory or a constant link ([RFC-7228], [ETSI-303-645],
  [NIST-800-53] SC-5).

**Why:** an overlay that runs on small boards meets exhaustion first; an unbounded input is a denial of
service waiting for its sender. A cap on every message is the wrong bound: it limits what the
application may say, and a peer still fills memory with many messages under it. What has to be bounded
is the memory, and a transport with flow control already makes the sender wait, as long as no stream
is ever left unread ([RFC-9308]).

**From the philosophy** — T6, T8; G5, G7: small machines count (T6, G5), and an honest library says
where its limits are (T8, G7).

### X. Sovereign and Private by Default

**Nothing unwritten connects.** egregora talks only to the members its network layer admits and its
discoveries find; no default names a third party's server, relay or entry node, and egregora sends no
telemetry.

- **A group reaches only its own members.** No message of a group is sent to anyone outside it.
- **Nothing readable to an outsider.** Every message travels inside the network layer's encryption,
  and the beacon — the one message that travels outside it — is encrypted under the group's key.
  What remains visible — that a host sends to a multicast group, the sizes and times of its packets —
  is written down in the specifications.
- **egregora carries; it does not keep.** What a member hears is offered to the application and kept
  only as long as the bounds of repair require.

**Why:** an overlay that phones home, or that trusts a stranger's server to find its members, has
handed its owner's group to someone else; one whose discovery is readable announces the group to
every listener on the network.

**From the philosophy** — T1, T2, T3, T8; G2, G3, G7: the group stays among the owner's machines (T1,
T3), with no third party in the path (T2, G2), only members heard (G3), and what egregora does not
protect said (T8, G7).

### XI. Audited Cryptography, Ed25519 Only

egregora's own cryptography is **Ed25519, and only Ed25519, for every signature** ([DJB-ED25519],
[RFC-8032]) — no configuration chooses another — and, for the beacon alone, an authenticated cipher
from a closed list: **ChaCha20-Poly1305** ([RFC-8439]), the default, or **AES-256-GCM**
([NIST-800-38D]), which the owner may choose. Bernstein's primitives win where the choice is free
([LIT-DUAL-EC], [LIT-SAFECURVES]). Signatures are ed25519-dalek's ([LIT-ED25519-DALEK]), checked
strictly, as merkv's and cygnus's are; the beacon's cipher is aws-lc-rs's ([LIT-AWS-LC]). Another
implementation enters only by the maintainer's decision, written as an Accepted Deviation of the
specification that uses it. A nonce never repeats under a key. A signer the application plugs in is
its own, and still signs with Ed25519.

**Why:** a signature scheme is only as strong as its weakest implementation, and a choice of
algorithms is a choice of weaknesses: one signature, fixed, leaves nothing to downgrade.

**From the philosophy** — T8; G7: the strongest means, by default, with nothing to negotiate down, and
their weak points written down.

### XII. An Opaque Library, a Typed Protocol

- **Every third-party crate whose use is complex** — the network layer, the cryptography, the
  encoding — is wrapped inside one module of egregora, and no public signature exposes it: replacing it
  is a change inside that module alone.
- **Every message is a value of a type egregora declares**, with its version; no message is assembled
  by hand, and every encoding a signature covers is canonical: one value, one byte string
  ([RFC-8949] §4.2).

**Why:** the machinery behind an overlay changes; whoever builds on egregora should not have to change
with it. One typed protocol in one place keeps two members from disagreeing on what a byte means.

**From the philosophy** — T4, T7; G5, G6: a foundation others build on must not shift under them (T4,
G6), and an adapter replaced without anyone noticing keeps the network layer pluggable (T7, G5).

### XIII. Explicit Errors

Every error of egregora is a variant of its module's error type, and says **what operation failed, on
what, why, and the limit or value involved** — the cause always travels with it, as its source. An
error reaches only the application or a member of the group, never anyone else ([NIST-800-53] SI-11).

**Why:** a vague message such as "gossip failed" costs a day; one that says "body of 70 012 bytes over
the limit of 65 536 from origin 4f2a…, incarnation 7, sequence 1 044" costs nothing.

**From the philosophy** — T8; G7: honesty, applied to failure.

### XIV. Distrust of Packages

egregora is its own code on established open-source dependencies. **Every package from a package
manager is received with distrust** ([NIST-800-218] PW.4.1): the list of direct dependencies is closed,
the number of locked packages has a ceiling, and lowering that number is a security goal. **Three
reasons admit a dependency, and only these: performance, reliability and simplicity** — a significant
gain, justified in writing, over what our own code would do. The same yardstick decides what leaves. No
dependency comes from a git URL or a registry other than crates.io; every network adapter egregora
ships sits behind a feature an application can turn off.

**Why:** hundreds of third-party packages cannot be audited by anyone, and a small board pays for each
one in flash and memory.

**From the philosophy** — T6, T7, T8; G7: every package fewer is less to carry (T6), less to understand
(T7), and less to attack or trust blindly (T8).

### XV. The Standards Are Complied With

egregora is anchored in standards and literature and complies with them. Each clause that governs a
domain is checked against the code: it complies, and the requirement says `[implemented]` with its
**Standard** line; it departs, and the code is corrected or the requirement stays `[pending]`. A
departure is never accepted by whoever writes the specification or the code: it goes to the maintainer
with the evidence, and only what the maintainer accepts enters *Accepted Deviations*, with concept,
reason, goal, means and safeguard.

**Why:** a standard is other people's experience, written. Ignoring it without deciding repeats the
mistakes it records.

**From the philosophy** — T8; G7: honesty about departures.

### XVI. Event-Driven, Publish and Subscribe First

egregora is designed **event-driven**, with a preference for **publish and subscribe**. A change — a
message heard, a member that arrived, was suspected, died or came back, a neighbour gained or lost — is
published when it happens, and every state egregora keeps is offered as a subscription that delivers the
whole state first and then each change. A timer stays only where no event exists — a heartbeat, the
beacon's Trickle, the repair's safety timer, a redial's wait — and never to ask periodically what an
event would say.

**Why:** a system that polls spends work when nothing changed and arrives late when something did.

**From the philosophy** — T7; G6: work only when something happens, and the whole picture at once.

### XVII. Ready for a Microcontroller

egregora is written to run, one day, wherever a group's members are — down to a microcontroller such
as an ESP32 — **with no loss of features and no loss of security**: the whole stack — the network layer
cygnus, egregora and the store merkv ([LIT-CYGNUS], [LIT-MERKV]) — usable by an application that has no
operating system's standard library. It stands beside Principle XVI: what runs on such a device reacts
to events, and spends nothing while nothing happens.

- **`std` is a feature, on by default.** Turned off, what is left builds on `core` and `alloc` alone;
  until that day, every module is written for it.
- **Pure logic is pure.** The wire format, the hello, the views, the tree, the watch — every format and
  every decision — use `core` and `alloc` alone: no lock, no file, no socket, no clock and no thread of
  their own; time comes in as a number, randomness through the interface the group is given. What
  needs an operating system — the driver, an adapter's network layer, the system's randomness — stays
  at the edge, in modules of its own.
- **Every bound written, every size known** (Principle IX), so the memory a deployment needs is counted
  before it runs.
- **Nothing traded for size.** A build for a microcontroller offers what the others offer, with the
  same checks; what cannot run there yet is said, never quietly left out.
- **Tuned both ways.** Where speed and footprint pull apart — a cache, an index, a window kept in
  memory, a buffer —, egregora offers both: a tuning for speed and fast in-memory access on a host with
  room, and one for a device short of memory or of processor; the same features and the same security
  under either, the choice the application's — a feature when it is made at build time, an option when
  at run time (Principle XVIII).

**Why:** a group is only as owned as the smallest device in it: a sensor that cannot join on the terms
a server joins on either joins on weaker ones, or through a gateway that speaks for it.

**From the philosophy** — T1, T6, T8; G5, G7: the group lives on its members' machines, the smallest
included (T1); small machines count (T6), and any machine carries egregora (G5); the same protection on
every member (T8, G7).

### XVIII. Zero-Cost Abstractions

egregora highly favours **zero-cost abstractions**, across the whole library: an abstraction costs
nothing at run time beyond the code it stands for. It stands beside Principles XVI and XVII.

- **Static first.** Where a choice is made when the program is built — the adapter of a network layer,
  the source of randomness, a feature —, it is a generic or a feature the compiler resolves, not a
  lookup at run time.
- **Dynamic only where the choice comes at run time.** What an application plugs in while it runs may
  be a trait object: asked once per link or per change where it can be, and on the hot path only where
  the layer under it already dispatches the same way.
- **The hot path adds nothing.** On every path a message takes, an abstraction adds no allocation, no
  copy, no lock and no indirection that hand-written code would not have; a type that only names a
  value — a member's key, which is its 32 bytes, a group's identifier, a link — is that value.
- **Measured, not assumed.** Where a cost is in doubt, it is measured on the slowest host egregora is
  tested on, and the measure is written beside the decision; an abstraction that costs at run time
  where none could is justified in the plan that adds it.

**Why:** a library pays for its abstractions in every program built on it, on every message; and on a
microcontroller (Principle XVII), what an abstraction costs is what the device has no more of.

**From the philosophy** — T6, T7, T8; G5, G6: small machines count, and nothing spends what they need
(T6, G5); simple at run time as in the source (T7); a foundation others build on without paying for its
abstractions (G6); the strongest protection affordable on the smallest member (T8).

## Hard Rules

They admit no exception, and every plan is checked against each one.

1. **Ed25519 is the only signature algorithm** (Principle XI). No configuration, feature or plugged-in
   signer chooses another.
2. **Only the primitives of Principle XI in egregora's own code.** Any other is an exception accepted by
   the maintainer and written in *Accepted Deviations*.
3. **No cryptographic implementation without a public audit enters without the maintainer's
   decision**, and none is replaced without asking.
4. **egregora makes no key, persists nothing, and its core opens nothing** (Principle I).
5. **Nothing unchecked is relayed or delivered** (Principle IV): no message that travels beyond the link
   it was sent on reaches a neighbour's queue, or is handed to the application as taken, before its
   signature is checked, its author judged and the application's own check took it.
6. **A link that does not keep the contract is refused** (Principle III).
7. **Every input from outside has a bound** (Principle IX).
8. **The core does no input or output** (Principle I): networks and discovery media are reached only
   through their interfaces.
9. **No private function calls a public function of the same module.** The public interface is a thin
   layer over the private logic, and the private logic does not depend on it.
10. **A function appears after everything it calls.** A file reads top to bottom, from the simple
    pieces to those that assemble them; it is not grouped by visibility nor with divider comments.
11. **Shared state changes through one function.** Every path that produces a new value converges on
    a single point that stores it; finding a value and storing it are separate functions.
12. **Loop state lives in the loop.** Counters, rate-limit stamps and the like are local variables of
    the loop, passed by reference, not global statics.
13. **Every function has a `///` comment stating its intent** — the problem it solves, how it relates
    to its neighbours, and the reason for a choice that is not obvious. A comment that describes
    behaviour that no longer exists is fixed in the same change.
14. **English everywhere.** Code, comments, logs, every text a person reads, and all documentation —
    specifications included — are English.
15. **No Python, except Spec Kit's.** Scripts are POSIX `sh`/`awk`, with no ShellCheck warning at any
    severity; a `disable=` carries its reason on the same line.
16. **Tests use throwaway keys, in a container with no route out.**
17. **A security problem is fixed now, on the branch at hand.** It never stays `[pending]` nor moves
    to a later branch; only the maintainer says one waits.
18. **A branch is cut from `master`, and only the maintainer merges**, with a merge commit. Nothing is
    pushed directly to `master`, and no branch is deleted.
19. **A standard's text never enters the repository.** It is read from `EGREGORA_STANDARDS_DIR`. Only a
    reference in `specs/standards.md` is cited, and a clause not checked against the full text carries
    the mark `(clause not verified)`.
20. **The specification is alive and has no past.** Each domain's specification says what the system
    does and must do now, in the present tense, edited in place. The past belongs to git.
21. **Specification deviations come first.** The list in `specs/deviations.md` MUST be empty before
    any new feature and before any specification is extended.
22. **Specifications are the *what*; documents are the *how* and the *why*.** Everything fundamental
    is in `specs/`, in full. Where the two disagree, the specification prevails, and the document is
    corrected in the same change.
23. **All development is specification-driven, with Spec Kit — and only so.** No change starts in the
    code, not even a one-line one: it starts in the specification and runs one of the paths of the
    Development Workflow.
24. **Development does not depend on an agent, and no agent advertises itself.** The repository keeps
    nothing that belongs to one agent, nor what Spec Kit generates for it. No tracked file, commit or
    PR description carries an agent's advertisement line; an agent ends its commits with its own
    `Co-Authored-By:` trailer, and nothing more.
25. **No container image holds a downloaded dependency or build output.** egregora has **one build
    image** (`image/Containerfile`), with a pinned Rust; builds run in a container of it, with the
    downloads and the build output mounted from a folder of the repository that git ignores — never a
    named volume. Every image pulled from a registry names its registry and a version.
26. **Every build is incremental, in a container as on the host.** A build with nothing changed ends in
    seconds, and a change rebuilds only what depends on it.
27. **Nothing unwritten connects** (Principle X). No default names a peer, a server, a relay or an
    entry node; each is reached only when the application names it.

## Development Workflow

### Only through specification, and only through Spec Kit

egregora is developed **only** through Spec-Driven Development (SDD), with
[Spec Kit](https://github.com/github/spec-kit) (Rule 23). It is the most recommended path and the one
that gives the best results: what is asked for is written before it is built, what was built is
checked against what was asked, and nothing the system does is left unwritten.

- **It is said, every time.** Every agent given a request for work says, before starting, that egregora
  is developed only through SDD with Spec Kit, and which of the paths below the request takes.
- **A request that goes around it gets a warning before anything else.** Code before the
  specification, a feature with no requirement, a change of behaviour that leaves the specification
  for later, work done outside Spec Kit's commands: the agent warns that **the repository clearly
  documents that this is not done**; that doing it **may create untracked specification deviations**;
  and that **SDD is the most recommended path and gives the best results**. It then offers the Spec
  Kit path that serves the request.
- **The environment is prepared before the work.** A fresh checkout has no Spec Kit. An agent that
  does not find Spec Kit's commands prepares the checkout for itself — `mise run agent-setup --
  <agent>` — before anything else; if it cannot, it says so and stops.

**All development starts by reading.** Before any change, **this constitution, in full** — its
philosophy and its goals first, for everything after them derives from them —, is read, then the
**specification of the domain the code belongs to**; when the change touches more than one domain, each
one's.

**No commit leaves the specification and the code disagreeing without it being written.** Whoever
changes behaviour changes the specification in the same change.

### Version 1, in steps

Version 1 is egregora whole: every principle above, specified, implemented and tested. It arrives in
steps — 0.1, 0.2, 0.3 and on —, each a set of domains specified and closed before the next begins, in
the order the README lists; a step never ships a domain half-built.

### Specification deviations come first

A **specification deviation** is a requirement the specification demands and the code does not meet.
It is written in two places that move together: the requirement carries the `[pending]` state in its
domain's specification, and gets a row in [`specs/deviations.md`](../../specs/deviations.md) — **one
deviation per row**, with what the specification requires and what the code does today. (Not to be
confused with a *standards deviation*, Principle XV.)

- **The deviation list MUST be empty before any new feature** — and before any extension or update
  of a specification. The code first catches up with what is already written.
- **A deviation closes in one of two ways, and only these.** Either the code is fixed until it meets
  the requirement; or the maintainer changes the requirement that deviates — and the code is brought to
  meet the new text **immediately, in the same task and on the same branch**.
- **The row leaves in the same commit in which the requirement's state changes.** There is no
  `[pending]` requirement without a row, nor a row without a `[pending]` requirement.
- **Code that breaks an `[implemented]` requirement is a deviation found:** the requirement goes back
  to `[pending]`, gets its row, and is fixed before anything else.
- **A new feature is born and closes on the same branch.** Its requirements enter as `[pending]` and
  leave `[implemented]` or `[field validation]` before the merge.
- **Only the maintainer opens a deviation on purpose.**

### The paths

All work runs one of these paths, through Spec Kit's commands. There is no change, however small,
outside them.

- **A new feature** runs the whole path: specify → clarify → plan → tasks → analyze → implement →
  converge (`/speckit-specify` → `/speckit-clarify` → `/speckit-plan` → `/speckit-tasks` →
  `/speckit-analyze` → `/speckit-implement` → `/speckit-converge`). The plan starts only after the
  maintainer answers the design questions.
- **Closing a deviation** starts at the plan and follows the same path: plan → tasks → analyze →
  implement → converge.
- **A fix** runs assess → fix → test (`/speckit-bug-assess` → `/speckit-bug-fix` →
  `/speckit-bug-test`). The domain's specification is read first, and corrected in the same change
  when the fix makes it false.
- **A refactor** runs plan → tasks → implement, against the specification the domain already has.
- **An idea not yet known to be worth specifying** goes first through assessment
  (`/speckit-assess-intake` → `-research` → `-define` → `-shape` → `-decide`).

### What every specification carries

- **Every specification carries the *what*, in full.** The *how* and the *why* live in `docs/`.
- **Every specification has the shape of Spec Kit's template** — its sections, in its order — and the
  quality checklist in `checklists/requirements.md`. The template in use is the one in
  `.specify/templates/overrides/`.
- **A specification says what, not with what.** Technology stays in a specification only where
  naming it is the clearest way to state the rule — the format that crosses the system's boundary, the
  security parameter, the cryptographic primitive —, and each domain's quality checklist lists those
  places. **That list is meant to shrink.**
- **Every functional requirement carries a state** — `[implemented]`, `[pending]` or
  `[field validation]` — and the trace to the standard, the code and the test. What only a real
  network or a real device confirms goes in the domain's `checklists/field.md`.
- **The plan, the tasks and the reports are kept**, as Spec Kit leaves them; in the PR that closes the
  work, the plan and the tasks move to `specs/NNN-domain/features/<number>-<name>/`.
- **Before every commit that touches code:** `mise run test`, `mise run lint` and `mise run clippy`.

## Governance

This constitution prevails over any other practice of egregora. Only the maintainer amends it, and an
amendment goes through the same review path as code.

**Everything derives from the philosophy.** No principle enters this constitution without its
reasoning from the philosophy: the tenets and the goals it serves, named, and why it serves them,
written beside it. No goal enters without the tenets that motivate it. A principle whose reasoning no
longer holds is changed or removed; and when a tenet changes, every goal and principle that cites it is
reviewed in the same amendment. Every plan says which goals its feature serves, and through which
tenets.

The version follows semantic versioning: **MAJOR** when a tenet, a goal, a principle or a rule is
removed or redefined incompatibly; **MINOR** when a tenet, a goal, a principle, a rule or a section is
added or expanded; **PATCH** for clarification and wording.

Every plan carries the *Constitution Check* and the list of *Open Specification Deviations*, and a
violation passes only when justified in *Complexity Tracking* and accepted by the maintainer. The
day-to-day working rules — commands, code conventions, the PR process — are in
[`AGENTS.md`](../../AGENTS.md), which is subordinate to this document.

**Version**: 3.0.0 | **Ratified**: 2026-12-16 | **Last Amended**: 2026-12-28

# Research: cygnus's adapter

**Feature**: `feature/005-cygnus-adapter` · **Plan**: [plan.md](plan.md)

Each decision answers a question of the plan's questionnaire, or one the specification leaves to the
design, with why, and what else was weighed. Where cygnus has already decided the same question,
egregora follows it ([LIT-CYGNUS]); where iroh, under cygnus, has, egregora is inspired by it
([LIT-IROH]).

---

## R1 — A link is a cygnus connection

- **Decision** (maintainer, 2026-12-26): each link is a cygnus connection of its own, carrying one
  stream. The dialing end opens the stream with the tag 0; the accepting end takes it. The link opens
  when the stream exists on that end, and closes with the connection.
- **Why**: a link and a connection then live and die together, and cygnus's admission judges each one.
  egregora's delivery classes (step 0.5) become streams of the link's connection, with their
  priorities, without any change of what a link is.
- **Alternatives**: one connection per peer, a stream per link, which saves a handshake and an
  admission (about a millisecond) when one peer shares two groups — declined: a stream would mean a
  group now and a delivery class later, and closing a link would close nothing at cygnus's level.
- **Cost**: two groups shared with one peer make two connections; each counts against the endpoint's
  ceiling of connections (cygnus `Options::connections`).

## R2 — The protocol the links run under

- **Decision**: the adapter runs under one of the endpoint's two protocols: cygnus's members' protocol
  (`Protocol::Members`, the default, FR-012), or the endpoint's own (`Protocol::Endpoint`). The
  application gives the protocol's name to cygnus when it binds the endpoint (`Options::members_alpn`
  with `Options::members` on, or `Options::alpn`); the adapter dials and accepts on it alone.
- **Why**: cygnus 0.2 serves exactly these two protocols, and each has its dial and its accept. The
  members' protocol is the one cygnus serves to the replication an application plugs in, which runs
  over egregora.
- **Consequence**: one adapter per endpoint and protocol: the adapter takes every connection accepted on
  its protocol, so nothing else may accept there. A dial on a protocol the endpoint does not serve fails
  at once, naming it, as cygnus reports it.

## R3 — Addresses: a key, and the locators it is reached at

- **Decision**: an address is version 1 of the adapter's format: the byte `1`, the member's key in 32
  bytes, then its locators, each the byte `4` or `6`, the IP address in 4 or 16 bytes and the port in 2,
  big-endian, as many as fit in egregora's 256 bytes (at least 11). Decoding is strict: another version,
  another family byte, a cut locator or a trailing byte refuses the address, naming why.
  - The member's own address (`Adapter::local`) is its key and the locators cygnus knows for it
    (`Endpoint::locators`), in cygnus's order.
  - An incoming link's address is the peer's key and, on a direct path, the IP address and port it
    speaks from — where it listens, since cygnus sends and receives on one socket, or its router's
    mapping. On a relayed path, the key alone.
  - A dial reads the key from the address. When cygnus's members' table holds a record for the key, or
    the address names no locator, it dials with none: cygnus then finds the record's locators and home
    relay, or the peers its configuration names. Otherwise it dials the address's locators.
- **Why**: to cygnus, a peer is its key, and its members' table says how it is reached (cygnus specs
  004, 007): a record its owner signed, with its relay. A dial that names locators takes no relay
  (cygnus 004 FR-025), so an address's locators serve only where no record does: the first contacts an
  application gives, on a network not yet replicated.
- **Alternatives**: the key alone, which leaves a member no way in before its table holds a record;
  locators always, which loses the relay to a member behind a NAT that holepunching alone cannot cross.

## R4 — Opening a link

- **Decision**: the dialing end opens the link's stream right after cygnus admits the connection, and
  reports the link opened with the key cygnus proved. The accepting end waits for that stream at most
  the hello's deadline (5 s), then reports the link opened; a stream with another tag, or none in time,
  closes the connection.
- **Why**: the core sends its hello when a link opens; the dialing end's stream reaches the other end
  with that hello. cygnus has proved the key and admitted the peer before either end reports anything,
  so `Opened` always names a key (001 FR-002).

## R5 — Sending

- **Decision**: `Adapter::send` puts the message in the link's queue and returns: at most 64 messages
  and 256 KiB wait per link. A message that would pass either bound is refused, and the driver closes
  the link (as it closes any link whose send failed). One writer task per link sends what waits, every
  message waiting in one call of cygnus's stream.
- **Why**: the driver calls the adapter from its one task and must never wait on it. 64 messages is a
  link's burst (`specs/001-links`, *Limits*); 256 KiB bounds a host's memory for sending to 16 MiB at
  the 64 links a group holds — a peer that reads slower than that is dropped rather than buffered.

## R6 — Receiving

- **Decision**: one reader task per link reports each whole message cygnus's stream delivers. The end
  of the peer's stream closes the link (`CloseReason::Network`, "the peer ended the link"); a failure of
  the stream or the connection closes it with cygnus's reason.
- **Bound**: cygnus refuses a message over its endpoint's ceiling (`Options::message`, 4 MiB by
  default) before egregora sees it; egregora refuses one over 64 KiB before decoding it. An endpoint
  that carries egregora alone sets its ceiling to egregora's, so that a link never holds more.

## R7 — Closing

- **Decision**: `Adapter::close` ends the link's stream after the messages waiting in its queue, then
  waits for the peer to close the connection — the peer closes it when it reads the end of the stream
  —, at most 5 s, the hello's deadline, after which it closes it itself. cygnus's code is 0 either way.
- **Why**: closing a QUIC connection drops what is not yet delivered; ending the stream first is how
  "after delivering what was sent on it" (`Adapter::close`) holds. The reasons a peer must know travel
  as egregora's own messages (Disconnect, Goodbye); the rest are each end's own judgement, so a code per
  reason would tell the peer nothing it acts on.

## R8 — The round-trip time and the path, on events

- **Decision**: when a link opens, the adapter reports its round-trip time and its path's class. After
  that it reads both again on two events — a path change cygnus publishes for the peer's key
  (`Event::Path`), and each message the link receives — and reports the class when it changed, and the
  round-trip time when it moved by at least 5 ms from the one last reported.
- **Why**: cygnus gives the time as a value, not an event; reading it when a message arrives costs a
  read, and a timer would ask what an event says (Principle XVI). 5 ms is the margin by which iroh
  switches between two paths of one tier ([LIT-IROH], its biased RTT path selector): a smaller move
  cannot change a choice made with that margin. A subscriber to cygnus's events that falls behind skips
  events, so the path is read again with each message rather than trusted to the events alone.
- **Capabilities**: the five required, the round-trip time and the path's class. Not streams — the
  adapter interface sends on a link, not on a stream, until the delivery classes —, and not the
  interfaces' state, which cygnus does not give.

## R9 — The class of a path: direct or relayed

- **Decision** (maintainer, 2026-12-26): `PathClass` is `Direct` or `Relayed`. A path cygnus reports as
  direct, at an IP address and port, is `Direct`; one through a relay is `Relayed`; a path cygnus cannot
  place reports nothing.
- **Why**: iroh classes a path the same way — an IP path or a relay — and chooses by tier, every direct
  path before a relay, then by the lowest round-trip time ([LIT-IROH]); a path inside one local network
  wins by its time. A guess of "local" from the address would mislead: a private address reached across
  a VPN, a neighbour reached at its public address. iroh's "local" names only where an endpoint learned
  one of its own addresses, never a path.
- **Consequence**: `PathClass::Local` leaves the contract and the simulated network.

## R10 — The tests: cygnus's AWS-LC backend, a policy that admits

- **Decision** (maintainer, 2026-12-26): egregora's tests run cygnus on `cygnus-aws-lc`, the crate
  cygnus publishes with an AWS-LC backend — an implementation of `cygnus-core`'s backend interface, as
  any application's is —, as a development dependency alone; no build of the library holds it. Each
  endpoint has a throwaway key from a seed, presents no chain, and admits by a policy of the test's that
  admits the one key it expects.
- **Why**: `cygnus-core` 0.2 implements no cryptography; an endpoint needs a backend, and the
  application gives it. One published backend serves every crate built on cygnus — egregora, merkv,
  cygnus's own applications — where a copy in each would drift. AWS-LC is FIPS 140-3 validated, its
  ML-KEM formally verified. A chain needs a signature cygnus does not make; admission is cygnus's,
  through a policy it lets the application plug in, and the adapter's tests prove the adapter, not
  cygnus's chains.
- **Alternatives**: a copy of `cygnus-core`'s test backend in egregora's tests — chosen first, then
  replaced by the published crate (maintainer, same day); optional features of `cygnus-core` — declined:
  `cygnus-core` holds no cryptography (its Principle III), and a feature any crate of a build turns on
  is on for all of it.
- **Consequence**: the adapter's tasks wait for `cygnus-aws-lc` on crates.io, a feature of cygnus of its
  own. User Story 1's Independent Test speaks of endpoints that admit each other, not of chains of one
  network.

## R11 — Dependencies and features

- **Decision**: `cygnus-core` 0.2 from crates.io, optional, with no default feature, behind the feature
  `cygnus` — on by default (R2 of `001-links-and-views`), and turning on `tokio`, which the adapter's
  tasks run on. Development only: `cygnus-aws-lc`, the tests' backend (R10). The lock's new ceiling
  is measured.
- **Why**: an application builds its endpoint with the features of `cygnus-core` it wants — the TOML
  configuration, port mapping —; cargo joins them, and the adapter asks for none.

## R12 — A network layer's type in a public signature

- **Finding**: Principle XII asks that no public signature expose a wrapped crate. The adapter's
  constructor must take the endpoint the application built, a `cygnus-core` type: whoever builds a
  cygnus endpoint already names it, and the adapter has nothing else to carry links on.
- **Decision**: the endpoint appears in the constructor of `egregora::cygnus::Cygnus` alone, behind the
  feature `cygnus`; nothing else of egregora names cygnus, and the adapter interface stays the one every
  network layer meets. The plan's *Complexity Tracking* justifies it, for the maintainer to accept.
- **Consequence**: a new major version of `cygnus-core` is a breaking change of egregora's `cygnus`
  module.

## R13 — The microcontroller and zero cost (Principles XVII, XVIII)

- **Decision**: the address format is pure — `core` and `alloc` —; the rest of the adapter is at the
  edge, like the driver, on tokio and cygnus. The adapter is generic over the endpoint's store, as cygnus's
  endpoint is, so no store is chosen at run time.

## R14 — What the success criterion measures

- **Decision**: SC-001 is measured from the dial to both ends' hellos agreed, on loopback in the build
  image on a Raspberry Pi 4, the tests' build; the measure goes into the PR.

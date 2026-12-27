# Contract: cygnus's adapter

**Plan**: [plan.md](../plan.md) · **Requirement**: 001 FR-012

What an application sees of the adapter over cygnus (feature `cygnus`), and the address format two
members using it exchange inside egregora's joins. Everything else is the adapter interface every
network layer meets (`contract::Adapter`, 001 FR-004), unchanged.

## The interface

```rust
pub mod cygnus {
    /// The protocol the adapter's links run under: one of the two the endpoint serves.
    pub enum Protocol {
        /// cygnus's members' protocol (the endpoint bound with `Options::members` on); the default.
        Members,
        /// The endpoint's own protocol (`Options::alpn`).
        Endpoint,
    }

    /// The adapter over a cygnus endpoint: every link a connection of its own, admitted by cygnus.
    pub struct Cygnus<S: cygnus_core::members::Store = cygnus_core::members::MemoryStore> { /* … */ }

    impl<S: cygnus_core::members::Store> Cygnus<S> {
        /// The adapter over `endpoint`, under `protocol`, reporting on `events`; it starts accepting at
        /// once. Refused outside a tokio runtime.
        pub fn new(endpoint: Arc<cygnus_core::transport::Endpoint<S>>, protocol: Protocol, events: runtime::Events) -> Result<Cygnus<S>, Error>;
    }

    impl<S: cygnus_core::members::Store> Adapter for Cygnus<S> { /* capabilities, local, dial, send, close */ }

    /// The address of the member of key `key`, reached at `locators`: as many as fit, in their order.
    pub fn address(key: MemberKey, locators: &[SocketAddr]) -> Address;

    /// The key and the locators an address names, or why it does not read as one.
    pub fn read(address: &Address) -> Result<(MemberKey, Vec<SocketAddr>), Error>;

    /// The address format's version: 1.
    pub const VERSION: u8;
    /// The messages, and the bytes, that may wait on a link, those being sent included: 64 and 256 KiB.
    pub const QUEUE: usize;
    pub const QUEUE_BYTES: usize;

    /// Why the adapter refused (`NoRuntime`), or an address did not read (`Address { why }`).
    pub enum Error { NoRuntime, Address { why: Unreadable } }
    /// Why bytes are not an address of version 1, and where: `Short { len }`, `Version { found }`,
    /// `Family { found, at }`, `Cut { at, missing }`.
    pub enum Unreadable { /* … */ }
}
```

- **Capabilities**: `proven_peer`, `confidential`, `reliable_ordered`, `link_events`, `dial`, `rtt`,
  `path_class`. Not `streams` (until the delivery classes), not `interfaces`.
- **One adapter per endpoint and protocol**: it accepts every connection on its protocol.
- **The endpoint's message ceiling** (`Options::message`) is at least egregora's 64 KiB; an endpoint that
  carries egregora alone sets it to that.

## The address, version 1

```text
address  = version key *locator            ; at most 256 bytes
version  = %x01
key      = 32 OCTET                         ; the member's Ed25519 public key
locator  = %x04 4 OCTET port / %x06 16 OCTET port
port     = 2 OCTET                          ; big-endian
```

- Written by `address`: the key, then the locators in the order given, as many whole ones as fit.
- Read strictly by `read` and by a dial: any other version, family byte, a cut locator, or a byte after
  the last one refuses the address, naming why.
- **A dial** with an address: no locator, or a record for the key in the endpoint's members' table →
  cygnus dials the key with none, finding the record's locators and relay; else the address's
  locators.

## A link

- **Opening**: the dialing end opens the link's stream (tag 0) once cygnus admitted the connection; the
  accepting end takes it within 5 s, else closes the connection.
- **Address of an incoming link**: the key and, on a direct path, the IP address and port the peer
  speaks from; on a relayed one, the key alone.
- **Closing**: the stream ends after what waits; the peer closes the connection when it reads the end;
  after 5 s the closing end closes it itself. cygnus's code 0.
- **Reports**: at the opening, the round-trip time and the path; then, on a path change cygnus publishes
  for the peer's key, and with each message received, the path when its class changed and the time
  when it moved by 5 ms or more.

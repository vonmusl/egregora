# Contract: egregora's Public Interface, Step 0.1

**Specifications**: [001-links](../spec.md), [002-views](../../002-views/spec.md) · **Data model**:
[data-model.md](../data-model.md)

What an application — and an adapter's author — sees of the crate `egregora`. No third-party type
appears in any signature (Principle XII). Signatures are indicative; names and shapes are binding.

## The adapter interface (001 FR-004) — what the adapter over cygnus (feature `cygnus`) implements, and any other

```rust
pub trait Adapter: Send + Sync + 'static {
    fn capabilities(&self) -> Capabilities;
    fn dial(&self, address: &Address);                   // the result comes back as an event
    fn send(&self, link: LinkId, bytes: Vec<u8>) -> Result<(), SendError>;
    fn close(&self, link: LinkId, reason: CloseReason);
}
pub struct Events;                                       // the adapter's half of a bounded channel
impl Events { pub async fn report(&self, event: LinkEvent) -> Result<(), Stopped>; }
```

An adapter reports `LinkEvent::Opened` only for a link whose peer the network layer proved, with that
key; it delivers whole messages in order; and it reports each link's closing with its reason.

## Running a group over an adapter (feature `tokio`)

```rust
pub struct Host;                                         // one adapter, any number of groups
impl Host {
    pub fn start(adapter: impl Adapter, events: EventsReceiver, random: impl Random) -> Result<Host, StartError>;
    pub async fn join(&self, config: Config) -> Result<Group, JoinError>;   // 001 FR-013
}
pub struct Group;
impl Group {
    pub async fn subscribe(&self) -> Result<Subscription, SubscribeError>;  // 002 FR-009
    pub async fn contacts(&self, members: Vec<Member>) -> Result<(), JoinError>;
    pub async fn leave(self) -> Result<(), LeaveError>;                     // 002 FR-007
}
```

`Host::start` refuses an adapter whose capabilities lack a required one, naming each (001 FR-002).

## The core, without tokio

`core::Group` is public: an application, or the simulation, feeds it `Input`s — a `LinkEvent`, a
timer fired, the time, a call — and carries out the `Action`s it returns. `runtime::Host` is that loop
on tokio.

## The simulated network (001 FR-011)

```rust
pub struct Network;
impl Network {
    pub fn new(seed: u64, capabilities: Capabilities) -> Network;
    pub fn add(&mut self, config: Config) -> MemberKey;           // a member with a throwaway key
    pub fn link(&mut self, a: MemberKey, b: MemberKey, delay_ms: u64);
    pub fn cut(&mut self, a: MemberKey, b: MemberKey);
    pub fn partition(&mut self, sides: &[&[MemberKey]]);
    pub fn heal(&mut self);
    pub fn run_for(&mut self, ms: u64);                           // simulated time
    pub fn events(&self) -> &[(u64, MemberKey, GroupEvent)];      // what each member said, when
    pub fn views(&self, member: MemberKey) -> Views;
}
```

## Randomness

```rust
pub trait Random: Send + 'static { fn next_u64(&mut self) -> u64; }
pub struct OsRandom;                                             // feature `os-random`
```

## Errors

One enum per module, with the operation, the peer's key and address where known, the cause as its
source, and the limit involved (Principle XIII): `StartError`, `JoinError`, `LeaveError`,
`SubscribeError`, `SendError`, `wire::Error`, `ConfigError`.

# Contract: egregora's Public Interface, Step 0.1

**Specifications**: [001-links](../../../spec.md), [002-views](../../../../002-views/spec.md) · **Data model**:
[data-model.md](../data-model.md)

What an application — and an adapter's author — sees of the crate `egregora`. No third-party type
appears in any signature (Principle XII). Signatures are indicative; names and shapes are binding.

## The adapter interface (001 FR-004) — what the adapter over cygnus (feature `cygnus`) implements, and any other

```rust
pub trait Adapter: Send + 'static {
    fn capabilities(&self) -> Capabilities;
    fn local(&self) -> Member;                           // this member: its key and its address
    fn dial(&self, address: &Address);                   // the result comes back as an event
    fn send(&self, link: LinkId, bytes: Vec<u8>) -> Result<(), SendError>;
    fn close(&self, link: LinkId, reason: &CloseReason);
}
pub fn events() -> (Events, EventsReceiver);             // a bounded channel of 128 (feature `tokio`)
pub struct Events;                                       // the adapter's half
impl Events { pub async fn report(&self, event: LinkEvent) -> Result<(), Stopped>; }
```

An adapter reports `LinkEvent::Opened { link, peer, address, dialed }` with the key the network layer
proved — `peer: None` where it proved none, and the link is then closed —; it delivers whole messages
in order; it reports each link's closing with its reason, and each failed dial with its cause; and,
where it declares them, round-trip times (`Rtt`), path classes (`Path`) and its interfaces going up or
down (`Interfaces`). Dropping every `Events` tells the host the adapter stopped.

## Running a group over an adapter (feature `tokio`)

```rust
pub struct Host;                                         // one adapter, any number of groups
impl Host {
    pub fn start(adapter: impl Adapter, events: EventsReceiver, random: impl Random) -> Result<Host, StartError>;
    pub async fn join(&self, config: Config) -> Result<Group, JoinError>;   // 001 FR-013
}
pub struct Group;
impl Group {
    pub fn id(&self) -> GroupId;
    pub async fn subscribe(&self) -> Result<Subscription, SubscribeError>;  // 002 FR-009
    pub async fn contacts(&self, members: Vec<Member>) -> Result<(), JoinError>;
    pub async fn counts(&self) -> Result<Counts, Stopped>;                  // 001 FR-010
    pub async fn leave(self) -> Result<(), LeaveError>;                     // 002 FR-007
}
impl Subscription { pub async fn next(&mut self) -> Option<GroupEvent>; }   // 1 024 deep
```

`Host::start` refuses an adapter whose capabilities lack a required one, naming each (001 FR-002), and
refuses to start outside a tokio runtime (`StartError::NoRuntime`).

## The core, without tokio

`core::Router` is public: one member over one adapter, in any number of groups. An application, or the
simulation, feeds it `Input`s — a `LinkEvent` or a timer fired — with the time and a `Random`, calls
`join`, `contacts` and `leave`, and carries out the `Action`s it returns (`take_actions`): dial, send,
close, set a timer, and tell the application a group's event (`Action::Event { group, event }`).
`runtime::Host` is that loop on tokio.

## The simulated network (001 FR-011)

```rust
pub struct Network;
impl Network {
    pub fn new(seed: u64, capabilities: Capabilities) -> Result<Network, StartError>;
    pub fn add(&mut self, config: Config) -> Result<MemberKey, JoinError>;  // a member with a throwaway key
    pub fn join(&mut self, member: MemberKey, config: Config) -> Result<(), JoinError>;
    pub fn contacts(&mut self, member: MemberKey, group: GroupId, members: Vec<Member>) -> Result<(), JoinError>;
    pub fn leave(&mut self, member: MemberKey);                   // a goodbye from every group
    pub fn crash(&mut self, member: MemberKey);                   // gone without a word
    pub fn link(&mut self, a: MemberKey, b: MemberKey, delay_ms: u64);  // the delay between two members
    pub fn delay_all(&mut self, delay_ms: u64);
    pub fn cut(&mut self, a: MemberKey, b: MemberKey);
    pub fn partition(&mut self, sides: &[&[MemberKey]]);
    pub fn heal(&mut self);
    pub fn run_for(&mut self, ms: u64);                           // simulated time
    pub fn trace(&mut self);                                      // keep every input and message from now
    pub fn events(&self) -> &[Said];                              // what each member said, when, in which group
    pub fn views(&self, member: MemberKey, group: GroupId) -> Option<Views>;
    pub fn counts(&self, member: MemberKey, group: GroupId) -> Option<Counts>;
    // and now, sent, traced, member, members, groups, measures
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
`SubscribeError`, `SendError`, `wire::Error`, `ConfigError`, `views::Error` (told as
`GroupEvent::Failed`), and `CloseReason` for every link that closes.

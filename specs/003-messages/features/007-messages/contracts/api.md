# Contract: egregora's Public Interface, Step 0.2

**Specifications**: [003-messages](../../../spec.md), [001-links](../../../../001-links/spec.md) FR-015, FR-016 ·
**Data model**: [data-model.md](../data-model.md) · **Research**: [R4](../research.md),
[R5](../research.md), [R12](../research.md), [R15](../research.md), [R16](../research.md)

What changes for an application, and for an adapter's author, from step 0.1. No third-party type
appears in any signature (Principle XII). Signatures are indicative; names and shapes are binding.

## The member's signer, and its incarnation (003 FR-002; 001 FR-015)

```rust
pub trait Signer: Send + 'static {
    fn key(&self) -> MemberKey;                          // the member's own key, the one its links prove
    fn sign(&self, bytes: &[u8]) -> [u8; 64];            // Ed25519, without prehash
}
impl Host {
    pub fn start<S: Signer>(adapter: impl Adapter, events: EventsReceiver, random: impl Random,
                            signer: S, incarnation: u64) -> Result<Host, StartError>;
}
```

The application keeps the incarnation across starts, greater at each start. `Host::start` refuses an
incarnation of 0, a signer whose key is not the adapter's member's (`StartError::Signer`), and a signer
whose probe signature does not check under its key (`StartError::Signer`), naming why.

## The judge (003 FR-004, FR-005)

```rust
pub enum Verdict { Member, NotMember, Hold }
pub trait Judge: Send + 'static {
    fn judge(&self, member: &MemberKey, credential: Option<&[u8]>) -> Verdict;
}
impl Host {
    pub async fn join(&self, config: Config, judge: Box<dyn Judge>) -> Result<Group, JoinError>;
}
pub struct Config {                                      // step 0.1's fields, and:
    pub credential: Option<Vec<u8>>,                     // 1 to 16 KiB, the judge's to read
    pub messages: Limits,                                // 003's limits, defaults by Limits::default()
}
```

The judge is asked once per origin, and again when the origin's credential changes or the application
calls `Group::judge_again`.

## Publishing, sending, and the rest (003 FR-001, FR-014)

```rust
impl Group {
    pub async fn publish(&self, body: Vec<u8>, content: Option<Vec<u8>>) -> Result<Name, PublishError>;
    pub async fn send(&self, to: MemberKey, body: Vec<u8>) -> Result<(), SendToError>;
    pub async fn credential(&self, credential: Option<Vec<u8>>) -> Result<(), JoinError>;
    pub async fn judge_again(&self) -> Result<(), JoinError>;
}
pub struct Name { pub origin: MemberKey, pub incarnation: u64, pub sequence: u64 }
```

`publish` refuses a body over the bound, a content name of more than 64 bytes or of none, a group the
member left, and a sequence that would pass its largest value; `send` refuses a member that is not a
neighbour, a body over the bound, and a link that closed — each naming why (FR-018).

## What the application hears (003 FR-015, FR-016)

```rust
pub enum GroupEvent {                                    // step 0.1's events, and:
    Message { origin: MemberKey, name: Name, content: Option<Arc<[u8]>>, body: Arc<[u8]> },
    Direct { from: MemberKey, body: Arc<[u8]> },
    Lost { origin: MemberKey, name: Option<Name>, content: Option<Arc<[u8]>> },
}
pub struct Counts {                                      // step 0.1's counts, and one per refusal of 003
    pub messages: Refusals,
}
```

A lost message is named by its name, or by its content name when it was announced by one.

## The adapter interface (001 FR-016)

```rust
pub struct SendError { pub link: LinkId, pub cause: String, pub full: Option<Vec<u8>> }
pub enum LinkEvent {                                     // step 0.1's events, and:
    Ready { link: LinkId },                              // a link that refused for being full takes more
}
```

An adapter that refuses a message because the link is full says so, giving the message back
(`full: Some(bytes)`), keeps the link open, and reports `Ready` once when it can take more; any other
refusal (`full: None`) closes the link, as in step 0.1. An adapter that refuses for being full
declares `Capabilities::ready`.

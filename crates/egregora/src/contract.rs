//! The contract between egregora and a network layer (`specs/001-links` FR-002 to FR-006).
//!
//! What a network layer must give a link — a proven peer, confidentiality, whole messages in order,
//! events, dialing — and what it may give, declared once as [`Capabilities`]; the identities and
//! addresses egregora passes along without reading them; the events an adapter reports and the
//! actions the core asks of it; and the [`Adapter`] interface itself (research R6).

use std::fmt;

use crate::core::GroupEvent;
use crate::wire;

/// The longest address an adapter may write, in bytes (`specs/001-links`, *Limits*).
pub const MAX_ADDRESS: usize = 256;

/// Writes the first eight bytes of a 32-byte name in hexadecimal, then an ellipsis: enough to tell
/// members apart in a message a person reads.
fn short(bytes: &[u8; 32], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    for byte in &bytes[..8] {
        write!(f, "{byte:02x}")?;
    }
    write!(f, "…")
}

/// A member's Ed25519 public key, as the network layer proved it. egregora never checks it: it
/// compares it, orders it and passes it on (001 FR-002).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MemberKey(pub [u8; 32]);

impl fmt::Debug for MemberKey {
    /// The key's first bytes, so a failed assertion stays readable.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        short(&self.0, f)
    }
}

impl fmt::Display for MemberKey {
    /// The key's first bytes, as every error and event names it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        short(&self.0, f)
    }
}

/// A group's identifier, which the application gives and every hello names (001 FR-008).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub [u8; 32]);

impl fmt::Debug for GroupId {
    /// The identifier's first bytes.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        short(&self.0, f)
    }
}

impl fmt::Display for GroupId {
    /// The identifier's first bytes.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        short(&self.0, f)
    }
}

/// An address longer than the limit (001 FR-005).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("an address of {size} bytes is over the limit of {limit} bytes")]
pub struct AddressError {
    /// The address's length.
    pub size: usize,
    /// The limit, [`MAX_ADDRESS`].
    pub limit: usize,
}

/// Bytes the adapter wrote to reach a member: egregora keeps them, passes them along with the key
/// they reach, and never reads inside them (001 FR-005). At most [`MAX_ADDRESS`] bytes.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Address(Vec<u8>);

impl Address {
    /// Takes the bytes an adapter wrote, refusing more than [`MAX_ADDRESS`] of them.
    pub fn new(bytes: Vec<u8>) -> Result<Address, AddressError> {
        if bytes.len() > MAX_ADDRESS {
            return Err(AddressError { size: bytes.len(), limit: MAX_ADDRESS });
        }
        Ok(Address(bytes))
    }

    /// The bytes, for the adapter that wrote them.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for Address {
    /// The address as text when it is printable, else its length: egregora does not read it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match std::str::from_utf8(&self.0) {
            Ok(text) if text.chars().all(|c| !c.is_control()) => write!(f, "{text:?}"),
            _ => write!(f, "<{} bytes>", self.0.len()),
        }
    }
}

impl fmt::Display for Address {
    /// As [`fmt::Debug`] does.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

/// How to reach a member: its key, and an address the adapter wrote.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Member {
    /// The member's key.
    pub key: MemberKey,
    /// Where the adapter reaches it.
    pub address: Address,
}

impl fmt::Display for Member {
    /// The key, then the address.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at {}", self.key, self.address)
    }
}

/// The driver's or the simulation's name for one link, unique for as long as the host runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LinkId(pub u64);

impl fmt::Display for LinkId {
    /// `link <number>`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "link {}", self.0)
    }
}

/// What a network layer gives a link, declared once by its adapter (`specs/001-links`, table *The
/// contract*). The first five are required; the others egregora uses where they are declared, and
/// does without where they are not (001 FR-003).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    /// Required: the peer is named by the Ed25519 key the network layer proved.
    pub proven_peer: bool,
    /// Required: confidentiality and integrity of everything the link carries.
    pub confidential: bool,
    /// Required: whole messages, delivered reliably and in order, both ways.
    pub reliable_ordered: bool,
    /// Required: an event when a link opens, and when it closes with its reason.
    pub link_events: bool,
    /// Required: dialing an address the adapter wrote.
    pub dial: bool,
    /// Optional: independent streams, each with its priority.
    pub streams: bool,
    /// Optional: a smoothed round-trip time per link.
    pub rtt: bool,
    /// Optional: the class of a path — direct or relayed.
    pub path_class: bool,
    /// Optional: the state of the host's network interfaces.
    pub interfaces: bool,
    /// Optional, and required of a layer that refuses a message for a full link: saying, with
    /// [`LinkEvent::Ready`], when that link can take more (001 FR-016).
    pub ready: bool,
}

impl Capabilities {
    /// Every required capability, and no optional one: the least an adapter may declare.
    pub fn required() -> Capabilities {
        Capabilities {
            proven_peer: true,
            confidential: true,
            reliable_ordered: true,
            link_events: true,
            dial: true,
            ..Capabilities::default()
        }
    }

    /// Every capability, required and optional.
    pub fn all() -> Capabilities {
        Capabilities { streams: true, rtt: true, path_class: true, interfaces: true, ready: true, ..Capabilities::required() }
    }

    /// The names of the required capabilities this declaration lacks, in the table's order.
    pub fn missing(&self) -> Vec<&'static str> {
        let required = [
            (self.proven_peer, "proven_peer"),
            (self.confidential, "confidential"),
            (self.reliable_ordered, "reliable_ordered"),
            (self.link_events, "link_events"),
            (self.dial, "dial"),
        ];
        required.iter().filter(|(given, _)| !given).map(|(_, name)| *name).collect()
    }

    /// Refuses a declaration that lacks a required capability, naming each one missing (001 FR-002).
    pub fn check(&self) -> Result<(), StartError> {
        let missing = self.missing();
        if missing.is_empty() { Ok(()) } else { Err(StartError::Missing { missing }) }
    }
}

/// Why egregora refused to start over an adapter (001 FR-002, FR-014).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StartError {
    /// The adapter does not declare every required capability of the contract.
    #[error("start refused: the adapter lacks the required capabilities {}", missing.join(", "))]
    Missing {
        /// Each capability missing, by name.
        missing: Vec<&'static str>,
    },
    /// The driver was started outside a tokio runtime, which it runs on.
    #[error("start refused: no tokio runtime to run the host's task on")]
    NoRuntime,
    /// The member's incarnation is 0; the application keeps it at 1 or more, greater at each start
    /// (001 FR-015).
    #[error("start refused: the member's incarnation is 0, below its least of 1")]
    Incarnation,
    /// The signer the application handed in does not sign for the member (003 FR-002).
    #[error("start refused: the signer {cause}")]
    Signer {
        /// Why: another key than the member's, or a probe signature that does not check.
        cause: String,
    },
}

/// The class of a path, where the adapter declares it (001 FR-003), as iroh classes one: straight to
/// the peer's IP address and port, or through a relay. A path inside one local network is a direct
/// one; it wins by its round-trip time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathClass {
    /// Straight to the peer, without a relay.
    Direct,
    /// Through a relay.
    Relayed,
}

/// Why a link closed — reported by the adapter, or chosen by egregora when it closes one.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CloseReason {
    /// A second link to a member that already had one (001 FR-007).
    #[error("a second link to a member that already has one")]
    Duplicate,
    /// The peer's key is the member's own (001 FR-007).
    #[error("the peer's key is the member's own")]
    OwnKey,
    /// The link opened without naming its peer's key (001 FR-002).
    #[error("the link opened without naming its peer's key")]
    NoPeerKey,
    /// The peer's hello named another group (001 FR-008).
    #[error("the peer's hello names another group, {theirs}")]
    OtherGroup {
        /// The group the peer named.
        theirs: GroupId,
    },
    /// The hellos share no protocol version (001 FR-008).
    #[error("no protocol version in common: ours {ours:?}, theirs {theirs:?}")]
    NoCommonVersion {
        /// The versions this member speaks.
        ours: Vec<u64>,
        /// The versions the peer named.
        theirs: Vec<u64>,
    },
    /// No hello within the hello's deadline (001 FR-008).
    #[error("no hello within the deadline of {limit_ms} ms")]
    HelloDeadline {
        /// The deadline.
        limit_ms: u64,
    },
    /// A neighbour request got no answer within its deadline (002 FR-004).
    #[error("no answer to a neighbour request within the deadline of {limit_ms} ms")]
    NoAnswer {
        /// The deadline.
        limit_ms: u64,
    },
    /// The group already held the most links it may (001 FR-010).
    #[error("the group already holds the limit of {limit} links")]
    TooManyLinks {
        /// The limit.
        limit: usize,
    },
    /// A message over the size bound, refused before a byte of it was decoded (001 FR-010).
    #[error("a message of {size} bytes is over the limit of {limit} bytes")]
    TooLarge {
        /// The message's size.
        size: usize,
        /// The limit.
        limit: usize,
    },
    /// A message that did not decode as a value of its type (001 FR-009).
    #[error("{error}")]
    Malformed {
        /// What the decoder refused, naming the type.
        error: wire::Error,
    },
    /// A neighbour request was refused, and the link has no other use (002 FR-008).
    #[error("a neighbour request was refused")]
    Refused,
    /// The link carries no neighbour and no step of the views (002 FR-008).
    #[error("the link carries no neighbour and no step of the views")]
    Unneeded,
    /// A neighbour made room and dropped the other end (002 FR-002).
    #[error("a neighbour made room")]
    Disconnected,
    /// The member left the group on purpose (002 FR-007).
    #[error("the member left the group")]
    Goodbye,
    /// The adapter stopped, closing every link it held.
    #[error("the adapter stopped")]
    AdapterStopped,
    /// The network layer closed the link, for the reason it gave.
    #[error("the network layer closed the link: {0}")]
    Network(String),
    /// The link took no more while more than its bound waited for it (001 FR-016).
    #[error("the link took no more while {waiting} messages and {bytes} bytes waited, over the limit of {limit_messages} messages and {limit_bytes} bytes")]
    Stuck {
        /// The messages waiting.
        waiting: usize,
        /// Their bytes.
        bytes: usize,
        /// The bound of messages.
        limit_messages: usize,
        /// The bound of bytes.
        limit_bytes: usize,
    },
}

/// What an adapter reports, through the driver's bounded channel, in the order it happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkEvent {
    /// A link opened: its peer's key as the network layer proved it, where it is reached, and
    /// whether this member dialed it.
    Opened {
        /// The link.
        link: LinkId,
        /// The peer's proven key; a link without one is closed (001 FR-002).
        peer: Option<MemberKey>,
        /// The peer's address: the one dialed, or the one the network layer gives for an
        /// incoming link.
        address: Address,
        /// Whether this member dialed it.
        dialed: bool,
    },
    /// One whole message arrived on a link.
    Message {
        /// The link.
        link: LinkId,
        /// The message's bytes, not yet decoded.
        bytes: Vec<u8>,
    },
    /// A link closed.
    Closed {
        /// The link.
        link: LinkId,
        /// Why.
        reason: CloseReason,
    },
    /// A dial failed before any link opened.
    DialFailed {
        /// The address dialed.
        address: Address,
        /// The network layer's reason.
        cause: String,
    },
    /// The smoothed round-trip time of a link, where declared.
    Rtt {
        /// The link.
        link: LinkId,
        /// The time, in milliseconds.
        ms: u64,
    },
    /// The class of a link's path, where declared.
    Path {
        /// The link.
        link: LinkId,
        /// The class.
        class: PathClass,
    },
    /// Whether the host has any network interface up, where declared.
    Interfaces {
        /// True while at least one interface is up.
        up: bool,
    },
    /// A link that refused a message for being full can take more, once after each such refusal,
    /// where declared (001 FR-016).
    Ready {
        /// The link.
        link: LinkId,
    },
}

/// What a timer is for: the only three kinds egregora sets, each where no event exists (research
/// R3, R12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimerKind {
    /// The hello's deadline of a link (001 FR-008).
    Hello(LinkId),
    /// The deadline of an answer to a neighbour request sent on a link (002 FR-004).
    Answer(LinkId),
    /// A member of a group's reserve whose wait ends (002 FR-005).
    Redial(GroupId),
    /// A group's contacts, to try again after the back-off (002 FR-001).
    Contacts(GroupId),
    /// The earliest safety deadline of a group's waits for bodies (003 FR-011).
    Spread(GroupId),
}

/// What the core asks of the driver or the simulation, which carries it out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Dial an address; the result comes back as [`LinkEvent::Opened`] or [`LinkEvent::DialFailed`].
    Dial(Address),
    /// Send a message on a link.
    Send {
        /// The link.
        link: LinkId,
        /// The encoded message.
        bytes: Vec<u8>,
    },
    /// Close a link, after delivering what was sent on it.
    Close {
        /// The link.
        link: LinkId,
        /// Why.
        reason: CloseReason,
    },
    /// Fire a timer at an instant, in the core's milliseconds.
    Timer {
        /// The instant.
        at: u64,
        /// What for.
        what: TimerKind,
    },
    /// Tell the application something about a group.
    Event {
        /// The group.
        group: GroupId,
        /// What happened.
        event: GroupEvent,
    },
}

/// A message the adapter could not send.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("send on {link} failed: {cause}")]
pub struct SendError {
    /// The link.
    pub link: LinkId,
    /// The network layer's reason.
    pub cause: String,
    /// The message, given back when the link is only full: the link stays open, and the adapter
    /// reports [`LinkEvent::Ready`] once it can take more (001 FR-016). `None` for any other
    /// refusal, which closes the link.
    pub full: Option<Vec<u8>>,
}

/// The interface a network layer meets to carry egregora (001 FR-004). The driver calls it from
/// one task; no call may wait on the driver, for the driver is what reads the adapter's events: a
/// dial's result, a message received and a link's closing come back through
/// [`crate::runtime::Events`].
pub trait Adapter: Send + 'static {
    /// What the network layer gives a link (001 FR-002, FR-003).
    fn capabilities(&self) -> Capabilities;
    /// This member, as the network layer names it: its proven key and an address others can dial.
    fn local(&self) -> Member;
    /// Dials an address; its result is an event.
    fn dial(&self, address: &Address);
    /// Sends one whole message on a link; a link that is only full gives the message back
    /// ([`SendError::full`]), where the adapter declares [`Capabilities::ready`].
    fn send(&self, link: LinkId, bytes: Vec<u8>) -> Result<(), SendError>;
    /// Closes a link, after delivering what was sent on it.
    fn close(&self, link: LinkId, reason: &CloseReason);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An address over the limit is refused, naming its size; one at the limit is kept whole.
    #[test]
    fn an_address_is_bounded() {
        assert_eq!(Address::new(vec![7; 257]), Err(AddressError { size: 257, limit: 256 }));
        assert_eq!(Address::new(vec![7; 256]).unwrap().as_bytes(), &[7; 256][..]);
    }

    /// A declaration lacking required capabilities names each one, in the table's order.
    #[test]
    fn missing_capabilities_are_named() {
        assert_eq!(Capabilities::required().check(), Ok(()));
        let lacking = Capabilities { confidential: false, dial: false, ..Capabilities::all() };
        let error = lacking.check().unwrap_err();
        assert_eq!(error, StartError::Missing { missing: vec!["confidential", "dial"] });
        assert!(error.to_string().contains("confidential, dial"));
    }
}

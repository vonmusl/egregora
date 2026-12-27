//! egregora's protocol, version 2 (`specs/001-links` FR-008, FR-009, FR-015;
//! `specs/003-messages`; `contracts/wire.md` of 003).
//!
//! Every message is a value of [`Message`], encoded as one definite CBOR array (RFC 8949 §4.2.1)
//! by egregora's own code, for the one subset it uses: unsigned integers, byte strings and arrays,
//! every head in its shortest form. The decoder takes only what the encoder writes — a longer head,
//! an indefinite length, another major type, a wrong item count, an unknown type, a field out of
//! its bound or a byte after the end is refused, naming the message's type — and is never handed
//! more than [`MAX_MESSAGE`] bytes (research R5 of 001). Every message after the hello carries the
//! sender's hop pair (research R7 of 003).

use alloc::sync::Arc;
use alloc::vec::Vec;
use core::fmt;

use crate::contract::{Address, GroupId, MAX_ADDRESS, Member, MemberKey};

/// The largest message, in bytes (`specs/001-links`, *Limits*).
pub const MAX_MESSAGE: usize = 64 * 1024;

/// The most versions a hello names (`specs/001-links`, *Limits*).
pub const MAX_VERSIONS: usize = 8;

/// The longest walk of a join, in hops (`specs/002-views`, *Limits*).
pub const MAX_HOPS: u8 = 6;

/// The versions of the protocol this build speaks, ascending: version 2 alone (research R8 of 003).
pub const VERSIONS: &[u64] = &[2];

/// The largest body a message carries: a message's bound, less what its own fields take at most
/// (`specs/003-messages`, *Limits*).
pub const MAX_BODY: usize = MAX_MESSAGE - 256;

/// The longest content name (`specs/003-messages`, *Limits*).
pub const MAX_CONTENT: usize = 64;

/// The longest credential (research R6 of 003).
pub const MAX_CREDENTIAL: usize = 16 * 1024;

/// The most names one frame carries (`specs/003-messages`, *Limits*).
pub const FRAME_NAMES: usize = 64;

/// The most bytes one frame of names takes, encoded whole (`specs/003-messages`, *Limits*).
pub const FRAME_BYTES: usize = 16 * 1024;

/// The most sequences one range names, and the window an origin is remembered by
/// (`specs/003-messages`, *Limits*).
pub const WINDOW: u64 = 1024;

/// The bytes of an Ed25519 signature.
pub const SIGNATURE: usize = 64;

/// What the signed bytes of every message begin with, and what never travels (research R3 of 003).
pub const SIGNING_CONTEXT: &[u8] = b"egregora message v1";

/// The major type of an unsigned integer.
const UNSIGNED: u8 = 0;

/// The major type of a byte string.
const BYTES: u8 = 2;

/// The major type of an array.
const ARRAY: u8 = 4;

/// The type of a message, as its first item gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Bytes whose type could not be read.
    Unknown,
    /// Type 0, the hello.
    Hello,
    /// Type 1, a join.
    Join,
    /// Type 2, a join walking on.
    ForwardJoin,
    /// Type 3, a request to become a neighbour.
    Neighbour,
    /// Type 4, the answer to it.
    NeighbourAnswer,
    /// Type 5, a neighbour dropped to make room.
    Disconnect,
    /// Type 6, a member leaving on purpose.
    Goodbye,
    /// Type 7, an origin's credential.
    Credential,
    /// Type 8, a message a member published, signed.
    Signed,
    /// Type 9, a frame of names.
    Names,
    /// Type 10, a request for a body.
    Want,
    /// Type 11, a link pruned from an origin's tree.
    Prune,
    /// Type 12, the answer that a body is no longer kept.
    Gone,
    /// Type 13, a body to one neighbour alone.
    Direct,
}

impl Kind {
    /// The kind of a type number, or `None` for a type egregora does not declare.
    fn of(number: u64) -> Option<Kind> {
        Some(match number {
            0 => Kind::Hello,
            1 => Kind::Join,
            2 => Kind::ForwardJoin,
            3 => Kind::Neighbour,
            4 => Kind::NeighbourAnswer,
            5 => Kind::Disconnect,
            6 => Kind::Goodbye,
            7 => Kind::Credential,
            8 => Kind::Signed,
            9 => Kind::Names,
            10 => Kind::Want,
            11 => Kind::Prune,
            12 => Kind::Gone,
            13 => Kind::Direct,
            _ => return None,
        })
    }

    /// The type number the protocol gives this kind; [`Kind::Unknown`] has none and is never
    /// encoded.
    fn number(self) -> u64 {
        match self {
            Kind::Unknown | Kind::Hello => 0,
            Kind::Join => 1,
            Kind::ForwardJoin => 2,
            Kind::Neighbour => 3,
            Kind::NeighbourAnswer => 4,
            Kind::Disconnect => 5,
            Kind::Goodbye => 6,
            Kind::Credential => 7,
            Kind::Signed => 8,
            Kind::Names => 9,
            Kind::Want => 10,
            Kind::Prune => 11,
            Kind::Gone => 12,
            Kind::Direct => 13,
        }
    }

    /// The items of a message of this kind: its type, then for all but the hello the version and
    /// the hop pair, then its own fields.
    fn items(self) -> u64 {
        let own = match self {
            Kind::Unknown => return 0,
            Kind::Hello => return 3,
            Kind::Disconnect | Kind::Goodbye => 0,
            Kind::Join | Kind::Neighbour | Kind::NeighbourAnswer | Kind::Names | Kind::Prune | Kind::Direct => 1,
            Kind::ForwardJoin | Kind::Credential | Kind::Gone => 2,
            Kind::Want => 3,
            Kind::Signed => 6,
        };
        4 + own
    }

    /// Whether a message of this kind is one of the views': the only ones a link's rate limits
    /// (`specs/001-links` FR-010).
    pub fn of_the_views(self) -> bool {
        matches!(
            self,
            Kind::Join | Kind::ForwardJoin | Kind::Neighbour | Kind::NeighbourAnswer | Kind::Disconnect | Kind::Goodbye
        )
    }
}

impl fmt::Display for Kind {
    /// The message's name, as the protocol's table writes it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Kind::Unknown => "unreadable",
            Kind::Hello => "hello",
            Kind::Join => "join",
            Kind::ForwardJoin => "forward join",
            Kind::Neighbour => "neighbour",
            Kind::NeighbourAnswer => "neighbour answer",
            Kind::Disconnect => "disconnect",
            Kind::Goodbye => "goodbye",
            Kind::Credential => "credential",
            Kind::Signed => "message",
            Kind::Names => "names",
            Kind::Want => "want",
            Kind::Prune => "prune",
            Kind::Gone => "gone",
            Kind::Direct => "direct",
        })
    }
}

/// The sender's hop pair: its incarnation, and the host's count of messages sent, carried by every
/// message after the hello (`specs/001-links` FR-015).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Hop {
    /// The sender's incarnation, 1 or more.
    pub incarnation: u64,
    /// The host's count, 1 or more, growing with every message.
    pub count: u64,
}

/// A content name: 1 to [`MAX_CONTENT`] bytes a publisher gives, the same for the same content
/// whoever publishes it (`specs/003-messages` FR-010).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Content(Arc<[u8]>);

impl Content {
    /// A content name, or `None` for no bytes or more than [`MAX_CONTENT`].
    pub fn new(bytes: &[u8]) -> Option<Content> {
        (!bytes.is_empty() && bytes.len() <= MAX_CONTENT).then(|| Content(Arc::from(bytes)))
    }

    /// Its bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The bytes it is shared as, with no copy.
    pub fn shared(&self) -> Arc<[u8]> {
        Arc::clone(&self.0)
    }
}

/// What a request names in an origin's tree: one message by its name there, or one content by its
/// content name (research R9, R13 of 003).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Selector {
    /// A message, by its incarnation and sequence.
    Name {
        /// The origin's incarnation.
        incarnation: u64,
        /// The sequence in it, 1 or more.
        sequence: u64,
    },
    /// A content, by its content name.
    Content(Content),
}

/// What a frame of names says one neighbour can give (research R10 of 003).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Announcement {
    /// Consecutive sequences of one origin's incarnation, `first` to `last`, fewer than
    /// [`WINDOW`] of them.
    Range {
        /// The origin.
        origin: MemberKey,
        /// Its incarnation.
        incarnation: u64,
        /// The first sequence, 1 or more.
        first: u64,
        /// The last, no less than the first.
        last: u64,
    },
    /// One content, in that origin's tree.
    Content {
        /// The origin.
        origin: MemberKey,
        /// The content name.
        content: Content,
    },
}

impl Announcement {
    /// The origin whose tree it names.
    pub fn origin(&self) -> MemberKey {
        match self {
            Announcement::Range { origin, .. } | Announcement::Content { origin, .. } => *origin,
        }
    }

    /// How many selectors it names: 1 to [`WINDOW`] for one the decoder took.
    pub fn count(&self) -> u64 {
        match self {
            Announcement::Range { first, last, .. } => last.saturating_sub(*first).saturating_add(1),
            Announcement::Content { .. } => 1,
        }
    }

    /// The selectors it names, walked without a list being made.
    pub fn selectors(&self) -> impl Iterator<Item = Selector> + '_ {
        let (first, last) = match self {
            Announcement::Range { first, last, .. } => (*first, *last),
            Announcement::Content { .. } => (1, 1),
        };
        (first..=last).map(move |sequence| match self {
            Announcement::Range { incarnation, .. } => Selector::Name { incarnation: *incarnation, sequence },
            Announcement::Content { content, .. } => Selector::Content(content.clone()),
        })
    }

    /// The bytes it takes, encoded.
    pub fn encoded_len(&self) -> usize {
        let mut out = Vec::with_capacity(96);
        announcement(&mut out, self);
        out.len()
    }
}

/// A message a member published, as it travels: its name, its content name, its body and its
/// origin's signature (`specs/003-messages` FR-001, FR-002).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signed {
    /// The member that published it.
    pub origin: MemberKey,
    /// Its incarnation.
    pub incarnation: u64,
    /// Its sequence in that incarnation, 1 or more.
    pub sequence: u64,
    /// Its content name, when the publisher gave one.
    pub content: Option<Content>,
    /// Its body.
    pub body: Arc<[u8]>,
    /// The origin's Ed25519 signature over [`signed_bytes`].
    pub signature: [u8; SIGNATURE],
}

/// A message of egregora's protocol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The first message each way on every link: the group, and the versions the sender speaks.
    Hello {
        /// The group the link is for.
        group: GroupId,
        /// The versions, ascending, without repeat, 1 to [`MAX_VERSIONS`] of them.
        versions: Vec<u64>,
    },
    /// A member joins through the receiver.
    Join {
        /// The joiner: the link's own peer.
        member: Member,
    },
    /// A join walks on.
    ForwardJoin {
        /// The joiner.
        member: Member,
        /// The hops left, 0 to [`MAX_HOPS`].
        hops: u8,
    },
    /// A request to become a neighbour.
    Neighbour {
        /// High priority: the sender has no neighbour.
        high: bool,
    },
    /// The answer to a join or a neighbour request.
    NeighbourAnswer {
        /// Whether the sender took the receiver as a neighbour.
        accepted: bool,
    },
    /// The sender dropped the receiver to make room, and keeps it in its reserve.
    Disconnect,
    /// The sender leaves the group on purpose.
    Goodbye,
    /// An origin's credential, before the first of its messages on the link.
    Credential {
        /// The origin.
        origin: MemberKey,
        /// The credential, 1 to [`MAX_CREDENTIAL`] bytes.
        credential: Arc<[u8]>,
    },
    /// A message a member published.
    Signed(Signed),
    /// Names the sender can give, 1 to [`FRAME_NAMES`] of them.
    Names(Vec<Announcement>),
    /// A request for a body.
    Want {
        /// The origin whose tree it is asked in.
        origin: MemberKey,
        /// What is asked.
        selector: Selector,
        /// Whether the link should push that origin's bodies from now on.
        graft: bool,
    },
    /// The receiver's link no longer pushes that origin's bodies.
    Prune {
        /// The origin.
        origin: MemberKey,
    },
    /// The sender no longer keeps what was asked.
    Gone {
        /// The origin whose tree it was asked in.
        origin: MemberKey,
        /// What was asked.
        selector: Selector,
    },
    /// A body to the receiver alone.
    Direct(Arc<[u8]>),
}

impl Message {
    /// The message's kind.
    pub fn kind(&self) -> Kind {
        match self {
            Message::Hello { .. } => Kind::Hello,
            Message::Join { .. } => Kind::Join,
            Message::ForwardJoin { .. } => Kind::ForwardJoin,
            Message::Neighbour { .. } => Kind::Neighbour,
            Message::NeighbourAnswer { .. } => Kind::NeighbourAnswer,
            Message::Disconnect => Kind::Disconnect,
            Message::Goodbye => Kind::Goodbye,
            Message::Credential { .. } => Kind::Credential,
            Message::Signed(_) => Kind::Signed,
            Message::Names(_) => Kind::Names,
            Message::Want { .. } => Kind::Want,
            Message::Prune { .. } => Kind::Prune,
            Message::Gone { .. } => Kind::Gone,
            Message::Direct(_) => Kind::Direct,
        }
    }
}

/// A message as the decoder read it: for all but the hello, the version and the hop pair it
/// carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    /// The message.
    pub message: Message,
    /// The version; `None` for a hello, which names every version instead.
    pub version: Option<u64>,
    /// The sender's hop pair; `None` for a hello.
    pub hop: Option<Hop>,
}

/// The rule bytes broke.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// More bytes than a message may have, refused before a byte was decoded.
    TooLarge {
        /// The size.
        size: usize,
        /// The limit.
        limit: usize,
    },
    /// The bytes end in the middle of an item.
    Truncated,
    /// A head whose argument has a shorter form.
    NotShortest {
        /// The argument.
        value: u64,
    },
    /// An indefinite length.
    Indefinite,
    /// A reserved additional information (28 to 30).
    Reserved {
        /// The additional information.
        info: u8,
    },
    /// An item of another major type than expected.
    MajorType {
        /// The major type expected.
        expected: u8,
        /// The major type found.
        found: u8,
    },
    /// An array of another length than the type's.
    Count {
        /// The items expected.
        expected: u64,
        /// The items found.
        found: u64,
    },
    /// A type egregora does not declare.
    UnknownType {
        /// The type found.
        found: u64,
    },
    /// A field outside its bound.
    OutOfBound {
        /// The field.
        field: &'static str,
        /// What was found: a value, or a length.
        found: u64,
        /// The bound, as the protocol's table writes it.
        bound: &'static str,
    },
    /// Versions not ascending, or repeated.
    Unordered,
    /// A join that names another member than the link's peer.
    NotThePeer,
    /// A message before the hello, or a second hello.
    OutOfOrder,
    /// A message under another version than the one the hellos agreed.
    Version {
        /// The version agreed.
        agreed: u64,
        /// The version the message carries.
        found: u64,
    },
    /// A hop pair that does not follow the last one: an incarnation below the greatest heard from
    /// the sender, or a count that did not grow (`specs/001-links` FR-015).
    Hop {
        /// The pair found.
        found: Hop,
        /// The pair it had to follow.
        after: Hop,
    },
    /// Bytes after the last item.
    Trailing {
        /// How many.
        found: usize,
    },
}

/// Names a major type as RFC 8949 §3.1 does.
fn major_name(major: u8) -> &'static str {
    match major {
        0 => "an unsigned integer",
        1 => "a negative integer",
        2 => "a byte string",
        3 => "a text string",
        4 => "an array",
        5 => "a map",
        6 => "a tag",
        _ => "a float or simple value",
    }
}

impl fmt::Display for Cause {
    /// The rule broken, in the protocol's words.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cause::TooLarge { size, limit } => write!(f, "{size} bytes, over the limit of {limit}"),
            Cause::Truncated => write!(f, "the bytes end in the middle of an item"),
            Cause::NotShortest { value } => write!(f, "a head whose argument {value} has a shorter form"),
            Cause::Indefinite => write!(f, "an indefinite length"),
            Cause::Reserved { info } => write!(f, "the reserved additional information {info}"),
            Cause::MajorType { expected, found } => {
                write!(f, "{} where {} was expected", major_name(*found), major_name(*expected))
            }
            Cause::Count { expected, found } => write!(f, "an array of {found} items where {expected} were expected"),
            Cause::UnknownType { found } => write!(f, "the unknown type {found}"),
            Cause::OutOfBound { field, found, bound } => write!(f, "the {field} {found} is outside {bound}"),
            Cause::Unordered => write!(f, "versions not ascending, or repeated"),
            Cause::NotThePeer => write!(f, "a joiner other than the link's peer"),
            Cause::OutOfOrder => write!(f, "a message before the hello, or a second hello"),
            Cause::Version { agreed, found } => write!(f, "version {found} where {agreed} was agreed"),
            Cause::Hop { found, after } => write!(
                f,
                "the hop pair ({}, {}) after ({}, {}): an incarnation that went back, or a count that did not grow",
                found.incarnation, found.count, after.incarnation, after.count
            ),
            Cause::Trailing { found } => write!(f, "{found} bytes after the last item"),
        }
    }
}

/// A message refused, naming its type, where the rule broke, and which.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a {kind} message refused at byte {offset}: {cause}")]
pub struct Error {
    /// The message's type, as far as it was read.
    pub kind: Kind,
    /// The offset of the item that broke the rule.
    pub offset: usize,
    /// The rule.
    pub cause: Cause,
}

/// Appends the head of an item of major type `major` whose argument is `value`, in its shortest
/// form (RFC 8949 §4.2.1).
fn head(out: &mut Vec<u8>, major: u8, value: u64) {
    let major = major << 5;
    if value < 24 {
        out.push(major | value as u8);
    } else if let Ok(value) = u8::try_from(value) {
        out.push(major | 24);
        out.push(value);
    } else if let Ok(value) = u16::try_from(value) {
        out.push(major | 25);
        out.extend_from_slice(&value.to_be_bytes());
    } else if let Ok(value) = u32::try_from(value) {
        out.push(major | 26);
        out.extend_from_slice(&value.to_be_bytes());
    } else {
        out.push(major | 27);
        out.extend_from_slice(&value.to_be_bytes());
    }
}

/// Appends a byte string.
fn bytes(out: &mut Vec<u8>, value: &[u8]) {
    head(out, BYTES, value.len() as u64);
    out.extend_from_slice(value);
}

/// Appends a member: its key and its address.
fn member(out: &mut Vec<u8>, value: &Member) {
    head(out, ARRAY, 2);
    bytes(out, &value.key.0);
    bytes(out, value.address.as_bytes());
}

/// Appends a selector.
fn selector(out: &mut Vec<u8>, value: &Selector) {
    match value {
        Selector::Name { incarnation, sequence } => {
            head(out, ARRAY, 3);
            head(out, UNSIGNED, 0);
            head(out, UNSIGNED, *incarnation);
            head(out, UNSIGNED, *sequence);
        }
        Selector::Content(content) => {
            head(out, ARRAY, 2);
            head(out, UNSIGNED, 1);
            bytes(out, content.as_bytes());
        }
    }
}

/// Appends an announcement.
fn announcement(out: &mut Vec<u8>, value: &Announcement) {
    match value {
        Announcement::Range { origin, incarnation, first, last } => {
            head(out, ARRAY, 5);
            head(out, UNSIGNED, 0);
            bytes(out, &origin.0);
            head(out, UNSIGNED, *incarnation);
            head(out, UNSIGNED, *first);
            head(out, UNSIGNED, *last);
        }
        Announcement::Content { origin, content } => {
            head(out, ARRAY, 3);
            head(out, UNSIGNED, 1);
            bytes(out, &origin.0);
            bytes(out, content.as_bytes());
        }
    }
}

/// The bytes an origin signs for a message of `group` — never sent: the context, then the encoding
/// of the group, the origin, the incarnation, the sequence, the content name (empty for none) and
/// the body (research R3 of 003).
pub fn signed_bytes(
    group: GroupId,
    origin: MemberKey,
    incarnation: u64,
    sequence: u64,
    content: Option<&Content>,
    body: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(SIGNING_CONTEXT.len() + 128 + body.len());
    out.extend_from_slice(SIGNING_CONTEXT);
    head(&mut out, ARRAY, 6);
    bytes(&mut out, &group.0);
    bytes(&mut out, &origin.0);
    head(&mut out, UNSIGNED, incarnation);
    head(&mut out, UNSIGNED, sequence);
    bytes(&mut out, content.map_or(&[][..], Content::as_bytes));
    bytes(&mut out, body);
    out
}

/// Encodes a message under the agreed `version`, with the sender's hop pair — neither of which the
/// hello, naming every version, carries — in the one form the decoder takes.
pub fn encode(message: &Message, version: u64, hop: Hop) -> Vec<u8> {
    let kind = message.kind();
    let mut out = Vec::with_capacity(match message {
        Message::Signed(signed) => signed.body.len() + 192,
        Message::Direct(body) => body.len() + 32,
        _ => 64,
    });
    head(&mut out, ARRAY, kind.items());
    head(&mut out, UNSIGNED, kind.number());
    if let Message::Hello { group, versions } = message {
        bytes(&mut out, &group.0);
        head(&mut out, ARRAY, versions.len() as u64);
        for each in versions {
            head(&mut out, UNSIGNED, *each);
        }
        return out;
    }
    head(&mut out, UNSIGNED, version);
    head(&mut out, UNSIGNED, hop.incarnation);
    head(&mut out, UNSIGNED, hop.count);
    match message {
        Message::Hello { .. } | Message::Disconnect | Message::Goodbye => {}
        Message::Join { member: joiner } => member(&mut out, joiner),
        Message::ForwardJoin { member: joiner, hops } => {
            member(&mut out, joiner);
            head(&mut out, UNSIGNED, u64::from(*hops));
        }
        Message::Neighbour { high } => head(&mut out, UNSIGNED, u64::from(*high)),
        Message::NeighbourAnswer { accepted } => head(&mut out, UNSIGNED, u64::from(*accepted)),
        Message::Credential { origin, credential } => {
            bytes(&mut out, &origin.0);
            bytes(&mut out, credential);
        }
        Message::Signed(signed) => {
            bytes(&mut out, &signed.origin.0);
            head(&mut out, UNSIGNED, signed.incarnation);
            head(&mut out, UNSIGNED, signed.sequence);
            bytes(&mut out, signed.content.as_ref().map_or(&[][..], Content::as_bytes));
            bytes(&mut out, &signed.body);
            bytes(&mut out, &signed.signature);
        }
        Message::Names(names) => {
            head(&mut out, ARRAY, names.len() as u64);
            for each in names {
                announcement(&mut out, each);
            }
        }
        Message::Want { origin, selector: asked, graft } => {
            bytes(&mut out, &origin.0);
            selector(&mut out, asked);
            head(&mut out, UNSIGNED, u64::from(*graft));
        }
        Message::Prune { origin } => bytes(&mut out, &origin.0),
        Message::Gone { origin, selector: asked } => {
            bytes(&mut out, &origin.0);
            selector(&mut out, asked);
        }
        Message::Direct(body) => bytes(&mut out, body),
    }
    out
}

/// Reads items from bytes, refusing anything the encoder would not have written.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    kind: Kind,
}

impl<'a> Reader<'a> {
    /// The error of a rule broken at `offset`, naming the message's type as far as it was read.
    fn fail(&self, offset: usize, cause: Cause) -> Error {
        Error { kind: self.kind, offset, cause }
    }

    /// Takes the next `count` bytes, or refuses bytes that end first.
    fn take(&mut self, count: usize) -> Result<&'a [u8], Error> {
        let end = self.at.checked_add(count).filter(|end| *end <= self.bytes.len());
        let Some(end) = end else {
            return Err(self.fail(self.at, Cause::Truncated));
        };
        let taken = &self.bytes[self.at..end];
        self.at = end;
        Ok(taken)
    }

    /// Reads a head of major type `major` and gives its argument.
    fn head(&mut self, major: u8) -> Result<u64, Error> {
        let start = self.at;
        let first = self.take(1)?[0];
        let found = first >> 5;
        if found != major {
            return Err(self.fail(start, Cause::MajorType { expected: major, found }));
        }
        let info = first & 0x1f;
        let (value, floor) = match info {
            0..=23 => return Ok(u64::from(info)),
            24 => (u64::from(self.take(1)?[0]), 24),
            25 => (u64::from(u16::from_be_bytes(self.take(2)?.try_into().unwrap_or_default())), 0x100),
            26 => (u64::from(u32::from_be_bytes(self.take(4)?.try_into().unwrap_or_default())), 0x1_0000),
            27 => (u64::from_be_bytes(self.take(8)?.try_into().unwrap_or_default()), 0x1_0000_0000),
            31 => return Err(self.fail(start, Cause::Indefinite)),
            _ => return Err(self.fail(start, Cause::Reserved { info })),
        };
        if value < floor {
            return Err(self.fail(start, Cause::NotShortest { value }));
        }
        Ok(value)
    }

    /// Reads an unsigned integer no greater than `max`, naming the field when it is.
    fn bounded(&mut self, field: &'static str, max: u64, bound: &'static str) -> Result<u64, Error> {
        let start = self.at;
        let value = self.head(UNSIGNED)?;
        if value > max {
            return Err(self.fail(start, Cause::OutOfBound { field, found: value, bound }));
        }
        Ok(value)
    }

    /// Reads an unsigned integer of 1 or more, naming the field when it is 0.
    fn positive(&mut self, field: &'static str) -> Result<u64, Error> {
        let start = self.at;
        let value = self.head(UNSIGNED)?;
        if value == 0 {
            return Err(self.fail(start, Cause::OutOfBound { field, found: 0, bound: "1 or more" }));
        }
        Ok(value)
    }

    /// Reads a byte string of `min` to `max` bytes, naming the field when it is not.
    fn bytes(&mut self, field: &'static str, min: usize, max: usize, bound: &'static str) -> Result<&'a [u8], Error> {
        let start = self.at;
        let length = self.head(BYTES)?;
        if length < min as u64 || length > max as u64 {
            return Err(self.fail(start, Cause::OutOfBound { field, found: length, bound }));
        }
        self.take(length as usize)
    }

    /// Reads the head of an array of exactly `expected` items.
    fn array(&mut self, expected: u64) -> Result<(), Error> {
        let start = self.at;
        let found = self.head(ARRAY)?;
        if found != expected {
            return Err(self.fail(start, Cause::Count { expected, found }));
        }
        Ok(())
    }

    /// Reads a 32-byte key or identifier.
    fn name(&mut self, field: &'static str) -> Result<[u8; 32], Error> {
        let taken = self.bytes(field, 32, 32, "32 bytes")?;
        let mut name = [0; 32];
        name.copy_from_slice(taken);
        Ok(name)
    }

    /// Reads a member: its key and its address.
    fn member(&mut self) -> Result<Member, Error> {
        self.array(2)?;
        let key = MemberKey(self.name("key")?);
        let address = self.bytes("address", 0, MAX_ADDRESS, "at most 256 bytes")?;
        let address = Address::new(address.to_vec()).unwrap_or_else(|_| unreachable!("bounded above"));
        Ok(Member { key, address })
    }

    /// Reads the versions of a hello: 1 to [`MAX_VERSIONS`] unsigned integers, ascending, none
    /// repeated.
    fn versions(&mut self) -> Result<Vec<u64>, Error> {
        let start = self.at;
        let count = self.head(ARRAY)?;
        if count == 0 || count > MAX_VERSIONS as u64 {
            return Err(self.fail(start, Cause::OutOfBound { field: "count of versions", found: count, bound: "1 to 8" }));
        }
        let mut versions = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let at = self.at;
            let version = self.head(UNSIGNED)?;
            if versions.last().is_some_and(|last| *last >= version) {
                return Err(self.fail(at, Cause::Unordered));
            }
            versions.push(version);
        }
        Ok(versions)
    }

    /// Reads a flag: 0 or 1.
    fn flag(&mut self, field: &'static str) -> Result<bool, Error> {
        Ok(self.bounded(field, 1, "0 or 1")? == 1)
    }

    /// Reads a content name of 1 to [`MAX_CONTENT`] bytes.
    fn content(&mut self) -> Result<Content, Error> {
        let taken = self.bytes("content name", 1, MAX_CONTENT, "1 to 64 bytes")?;
        Ok(Content::new(taken).unwrap_or_else(|| unreachable!("bounded above")))
    }

    /// Reads the head of a selector or an announcement and its form — 0 or 1 —, checking the head's
    /// count against the form's own.
    fn form(&mut self, counts: [u64; 2]) -> Result<u64, Error> {
        let start = self.at;
        let found = self.head(ARRAY)?;
        let form = self.bounded("form", 1, "0 or 1")?;
        let expected = counts[form as usize];
        if found != expected {
            return Err(self.fail(start, Cause::Count { expected, found }));
        }
        Ok(form)
    }

    /// Reads a selector.
    fn selector(&mut self) -> Result<Selector, Error> {
        if self.form([3, 2])? == 0 {
            let incarnation = self.positive("incarnation")?;
            let sequence = self.positive("sequence")?;
            return Ok(Selector::Name { incarnation, sequence });
        }
        Ok(Selector::Content(self.content()?))
    }

    /// Reads an announcement: a range of fewer than [`WINDOW`] sequences, or one content.
    fn announcement(&mut self) -> Result<Announcement, Error> {
        if self.form([5, 3])? == 0 {
            let origin = MemberKey(self.name("origin")?);
            let incarnation = self.positive("incarnation")?;
            let first = self.positive("first sequence")?;
            let start = self.at;
            let last = self.head(UNSIGNED)?;
            if last < first || last - first >= WINDOW {
                let bound = "the first sequence to 1023 after it";
                return Err(self.fail(start, Cause::OutOfBound { field: "last sequence", found: last, bound }));
            }
            return Ok(Announcement::Range { origin, incarnation, first, last });
        }
        let origin = MemberKey(self.name("origin")?);
        Ok(Announcement::Content { origin, content: self.content()? })
    }

    /// Reads a frame of names: 1 to [`FRAME_NAMES`] announcements.
    fn names(&mut self) -> Result<Vec<Announcement>, Error> {
        let start = self.at;
        let count = self.head(ARRAY)?;
        if count == 0 || count > FRAME_NAMES as u64 {
            return Err(self.fail(start, Cause::OutOfBound { field: "count of names", found: count, bound: "1 to 64" }));
        }
        (0..count).map(|_| self.announcement()).collect()
    }

    /// Reads a published message's fields.
    fn signed(&mut self) -> Result<Signed, Error> {
        let origin = MemberKey(self.name("origin")?);
        let incarnation = self.positive("incarnation")?;
        let sequence = self.positive("sequence")?;
        let content = self.bytes("content name", 0, MAX_CONTENT, "0 to 64 bytes")?;
        let body = self.bytes("body", 0, MAX_BODY, "at most 65 280 bytes")?;
        let taken = self.bytes("signature", SIGNATURE, SIGNATURE, "64 bytes")?;
        let mut signature = [0; SIGNATURE];
        signature.copy_from_slice(taken);
        Ok(Signed { origin, incarnation, sequence, content: Content::new(content), body: Arc::from(body), signature })
    }

    /// Refuses any byte after the last item.
    fn end(&self) -> Result<(), Error> {
        let left = self.bytes.len() - self.at;
        if left > 0 {
            return Err(self.fail(self.at, Cause::Trailing { found: left }));
        }
        Ok(())
    }
}

/// The type of an encoded message, read from its head and its first item alone, or `None` when
/// they do not read: what an observer counts messages by without decoding them.
pub fn kind_of(bytes: &[u8]) -> Option<Kind> {
    let mut reader = Reader { bytes, at: 0, kind: Kind::Unknown };
    reader.head(ARRAY).ok()?;
    Kind::of(reader.head(UNSIGNED).ok()?)
}

/// Decodes one message, with the version and the hop pair it carries — none for a hello, which
/// names every version instead — or refuses it, naming its type.
pub fn decode(bytes: &[u8]) -> Result<Decoded, Error> {
    let mut reader = Reader { bytes, at: 0, kind: Kind::Unknown };
    if bytes.len() > MAX_MESSAGE {
        return Err(reader.fail(0, Cause::TooLarge { size: bytes.len(), limit: MAX_MESSAGE }));
    }
    let count = reader.head(ARRAY)?;
    let at = reader.at;
    let number = reader.head(UNSIGNED)?;
    let Some(kind) = Kind::of(number) else {
        return Err(reader.fail(at, Cause::UnknownType { found: number }));
    };
    reader.kind = kind;
    if count != kind.items() {
        return Err(reader.fail(0, Cause::Count { expected: kind.items(), found: count }));
    }
    if kind == Kind::Hello {
        let group = GroupId(reader.name("group")?);
        let versions = reader.versions()?;
        reader.end()?;
        return Ok(Decoded { message: Message::Hello { group, versions }, version: None, hop: None });
    }
    if kind == Kind::Names && bytes.len() > FRAME_BYTES {
        let found = bytes.len() as u64;
        return Err(reader.fail(0, Cause::OutOfBound { field: "frame of names", found, bound: "16 KiB" }));
    }
    let version = reader.head(UNSIGNED)?;
    let incarnation = reader.positive("incarnation of the hop")?;
    let count = reader.positive("count of the hop")?;
    let message = match kind {
        Kind::Join => Message::Join { member: reader.member()? },
        Kind::ForwardJoin => {
            let member = reader.member()?;
            let hops = reader.bounded("hops left", u64::from(MAX_HOPS), "0 to 6")? as u8;
            Message::ForwardJoin { member, hops }
        }
        Kind::Neighbour => Message::Neighbour { high: reader.flag("priority")? },
        Kind::NeighbourAnswer => Message::NeighbourAnswer { accepted: reader.flag("answer")? },
        Kind::Disconnect => Message::Disconnect,
        Kind::Goodbye => Message::Goodbye,
        Kind::Credential => {
            let origin = MemberKey(reader.name("origin")?);
            let credential = reader.bytes("credential", 1, MAX_CREDENTIAL, "1 to 16 KiB")?;
            Message::Credential { origin, credential: Arc::from(credential) }
        }
        Kind::Signed => Message::Signed(reader.signed()?),
        Kind::Names => Message::Names(reader.names()?),
        Kind::Want => {
            let origin = MemberKey(reader.name("origin")?);
            let selector = reader.selector()?;
            Message::Want { origin, selector, graft: reader.flag("graft")? }
        }
        Kind::Prune => Message::Prune { origin: MemberKey(reader.name("origin")?) },
        Kind::Gone => {
            let origin = MemberKey(reader.name("origin")?);
            Message::Gone { origin, selector: reader.selector()? }
        }
        _ => Message::Direct(Arc::from(reader.bytes("body", 0, MAX_BODY, "at most 65 280 bytes")?)),
    };
    reader.end()?;
    Ok(Decoded { message, version: Some(version), hop: Some(Hop { incarnation, count }) })
}

#[cfg(test)]
mod tests;

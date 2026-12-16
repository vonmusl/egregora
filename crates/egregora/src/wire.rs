//! egregora's protocol, version 1 (`specs/001-links` FR-008, FR-009; `contracts/wire.md`).
//!
//! Every message is a value of [`Message`], encoded as one definite CBOR array (RFC 8949 §4.2.1)
//! by egregora's own code, for the one subset it uses: unsigned integers, byte strings and arrays,
//! every head in its shortest form. The decoder takes only what the encoder writes — a longer head,
//! an indefinite length, another major type, a wrong item count, an unknown type, a field out of
//! its bound or a byte after the end is refused, naming the message's type — and is never handed
//! more than [`MAX_MESSAGE`] bytes (research R5).

use std::fmt;

use crate::contract::{Address, GroupId, MAX_ADDRESS, Member, MemberKey};

/// The largest message, in bytes (`specs/001-links`, *Limits*).
pub const MAX_MESSAGE: usize = 64 * 1024;

/// The most versions a hello names (`specs/001-links`, *Limits*).
pub const MAX_VERSIONS: usize = 8;

/// The longest walk of a join, in hops (`specs/002-views`, *Limits*).
pub const MAX_HOPS: u8 = 6;

/// The versions of the protocol this build speaks, ascending.
pub const VERSIONS: &[u64] = &[1];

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
        }
    }

    /// The items of a message of this kind, its type included.
    fn items(self) -> u64 {
        match self {
            Kind::Unknown => 0,
            Kind::Hello | Kind::Join | Kind::Neighbour | Kind::NeighbourAnswer => 3,
            Kind::ForwardJoin => 4,
            Kind::Disconnect | Kind::Goodbye => 2,
        }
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
        })
    }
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
        }
    }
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

/// Encodes a message under the agreed `version` — which the hello, naming every version, does not
/// carry — in the one form the decoder takes.
pub fn encode(message: &Message, version: u64) -> Vec<u8> {
    let kind = message.kind();
    let mut out = Vec::with_capacity(64);
    head(&mut out, ARRAY, kind.items());
    head(&mut out, UNSIGNED, kind.number());
    match message {
        Message::Hello { group, versions } => {
            bytes(&mut out, &group.0);
            head(&mut out, ARRAY, versions.len() as u64);
            for each in versions {
                head(&mut out, UNSIGNED, *each);
            }
        }
        Message::Join { member: joiner } => {
            head(&mut out, UNSIGNED, version);
            member(&mut out, joiner);
        }
        Message::ForwardJoin { member: joiner, hops } => {
            head(&mut out, UNSIGNED, version);
            member(&mut out, joiner);
            head(&mut out, UNSIGNED, u64::from(*hops));
        }
        Message::Neighbour { high } => {
            head(&mut out, UNSIGNED, version);
            head(&mut out, UNSIGNED, u64::from(*high));
        }
        Message::NeighbourAnswer { accepted } => {
            head(&mut out, UNSIGNED, version);
            head(&mut out, UNSIGNED, u64::from(*accepted));
        }
        Message::Disconnect | Message::Goodbye => head(&mut out, UNSIGNED, version),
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

    /// Refuses any byte after the last item.
    fn end(&self) -> Result<(), Error> {
        let left = self.bytes.len() - self.at;
        if left > 0 {
            return Err(self.fail(self.at, Cause::Trailing { found: left }));
        }
        Ok(())
    }
}

/// Decodes one message, with the version it carries — `None` for a hello, which names every
/// version instead — or refuses it, naming its type.
pub fn decode(bytes: &[u8]) -> Result<(Message, Option<u64>), Error> {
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
        return Ok((Message::Hello { group, versions }, None));
    }
    let version = reader.head(UNSIGNED)?;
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
        _ => Message::Goodbye,
    };
    reader.end()?;
    Ok((message, Some(version)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decodes a lowercase hexadecimal vector.
    fn unhex(text: &str) -> Vec<u8> {
        let text: String = text.split_whitespace().collect();
        (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap()).collect()
    }

    /// The fixed member of the vectors: key 0x11 × 32, address "a".
    fn joiner() -> Member {
        Member { key: MemberKey([0x11; 32]), address: Address::new(b"a".to_vec()).unwrap() }
    }

    /// Every message of `contracts/wire.md`, encoded with fixed keys and addresses, byte by byte.
    fn vectors() -> Vec<(Message, &'static str)> {
        let key = "5820 1111111111111111111111111111111111111111111111111111111111111111";
        let group = "5820 2222222222222222222222222222222222222222222222222222222222222222";
        let member = format!("82 {key} 4161");
        let leak = |text: String| -> &'static str { Box::leak(text.into_boxed_str()) };
        vec![
            (Message::Hello { group: GroupId([0x22; 32]), versions: vec![1, 2] }, leak(format!("83 00 {group} 82 01 02"))),
            (Message::Join { member: joiner() }, leak(format!("83 01 01 {member}"))),
            (Message::ForwardJoin { member: joiner(), hops: 6 }, leak(format!("84 02 01 {member} 06"))),
            (Message::Neighbour { high: true }, "83 03 01 01"),
            (Message::NeighbourAnswer { accepted: false }, "83 04 01 00"),
            (Message::Disconnect, "82 05 01"),
            (Message::Goodbye, "82 06 01"),
        ]
    }

    /// Each vector encodes to its bytes and decodes back, with the version for all but the hello.
    #[test]
    fn every_message_matches_its_vector() {
        for (message, expected) in vectors() {
            let encoded = encode(&message, 1);
            assert_eq!(encoded, unhex(expected), "{:?}", message.kind());
            let version = if message.kind() == Kind::Hello { None } else { Some(1) };
            assert_eq!(decode(&encoded), Ok((message, version)));
        }
    }

    /// The non-shortest form of every message's first head is refused, as is a longer version.
    #[test]
    fn a_longer_head_is_refused() {
        for (message, _) in vectors() {
            let mut encoded = encode(&message, 1);
            let count = encoded[0] & 0x1f;
            encoded.splice(0..1, [0x98, count]);
            let error = decode(&encoded).unwrap_err();
            assert_eq!(error.cause, Cause::NotShortest { value: u64::from(count) }, "{:?}", message.kind());
        }
        let error = decode(&unhex("83 03 18 01 01")).unwrap_err();
        assert_eq!((error.kind, error.offset, error.cause), (Kind::Neighbour, 2, Cause::NotShortest { value: 1 }));
    }

    /// Every other broken form is refused, naming the type and the rule.
    #[test]
    fn broken_messages_are_refused() {
        let cases: [(&str, Kind, Cause); 11] = [
            ("9f 03 01 01 ff", Kind::Unknown, Cause::Indefinite),
            ("a3 03 01 01", Kind::Unknown, Cause::MajorType { expected: ARRAY, found: 5 }),
            ("84 03 01 01 00", Kind::Neighbour, Cause::Count { expected: 3, found: 4 }),
            ("83 07 01 01", Kind::Unknown, Cause::UnknownType { found: 7 }),
            ("83 03 01 02", Kind::Neighbour, Cause::OutOfBound { field: "priority", found: 2, bound: "0 or 1" }),
            ("83 03 01 01 00", Kind::Neighbour, Cause::Trailing { found: 1 }),
            ("83 03 01", Kind::Neighbour, Cause::Truncated),
            ("83 00 5801 22 81 01", Kind::Hello, Cause::NotShortest { value: 1 }),
            ("83 00 41 22 81 01", Kind::Hello, Cause::OutOfBound { field: "group", found: 1, bound: "32 bytes" }),
            ("82 05 61", Kind::Disconnect, Cause::MajorType { expected: UNSIGNED, found: 3 }),
            ("83 04 01 1c", Kind::NeighbourAnswer, Cause::Reserved { info: 28 }),
        ];
        for (bytes, kind, cause) in cases {
            let error = decode(&unhex(bytes)).unwrap_err();
            assert_eq!((error.kind, error.cause), (kind, cause), "{bytes}");
        }
    }

    /// A walk over 6 hops, an address over 256 bytes, and versions out of order, repeated, none
    /// or more than eight are each refused.
    #[test]
    fn fields_out_of_their_bound_are_refused() {
        let walk = encode(&Message::ForwardJoin { member: joiner(), hops: 7 }, 1);
        assert_eq!(decode(&walk).unwrap_err().cause, Cause::OutOfBound { field: "hops left", found: 7, bound: "0 to 6" });

        let mut long = encode(&Message::Join { member: joiner() }, 1);
        long.truncate(long.len() - 2);
        long.extend_from_slice(&[0x59, 0x01, 0x01]);
        long.extend_from_slice(&[0; 257]);
        let error = decode(&long).unwrap_err();
        assert_eq!(error.cause, Cause::OutOfBound { field: "address", found: 257, bound: "at most 256 bytes" });

        let group = GroupId([0x22; 32]);
        for (versions, cause) in [
            (vec![2, 1], Cause::Unordered),
            (vec![1, 1], Cause::Unordered),
            (vec![], Cause::OutOfBound { field: "count of versions", found: 0, bound: "1 to 8" }),
            ((1..=9).collect(), Cause::OutOfBound { field: "count of versions", found: 9, bound: "1 to 8" }),
        ] {
            let hello = encode(&Message::Hello { group, versions }, 0);
            assert_eq!(decode(&hello).unwrap_err().cause, cause);
        }
    }

    /// Bytes over 64 KiB are refused before a byte of them is read.
    #[test]
    fn a_message_over_the_bound_is_refused_unread() {
        let error = decode(&vec![0xff; MAX_MESSAGE + 1]).unwrap_err();
        assert_eq!(error, Error { kind: Kind::Unknown, offset: 0, cause: Cause::TooLarge { size: 65_537, limit: 65_536 } });
    }
}

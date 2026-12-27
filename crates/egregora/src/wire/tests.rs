//! The protocol's vectors and refusals (`contracts/wire.md` of 003).

use super::*;

/// Decodes a lowercase hexadecimal vector.
fn unhex(text: &str) -> Vec<u8> {
    let text: String = text.split_whitespace().collect();
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap()).collect()
}

/// A byte, `count` times, in hexadecimal.
fn repeat(byte: &str, count: usize) -> String {
    byte.repeat(count)
}

/// The hop pair of the vectors.
const HOP: Hop = Hop { incarnation: 3, count: 5 };

/// The fixed member of the vectors: key 0x11 × 32, address "a".
fn joiner() -> Member {
    Member { key: MemberKey([0x11; 32]), address: Address::new(b"a".to_vec()).unwrap() }
}

/// The fixed origin of the vectors: 0x33 × 32.
const ORIGIN: MemberKey = MemberKey([0x33; 32]);

/// The content name "c".
fn c() -> Content {
    Content::new(b"c").unwrap()
}

/// A message the vectors carry: origin 0x33, incarnation 1, sequence 24, content "c" or none, body
/// "hi", signature 0x44 × 64.
fn signed(content: Option<Content>) -> Signed {
    Signed { origin: ORIGIN, incarnation: 1, sequence: 24, content, body: Arc::from(&b"hi"[..]), signature: [0x44; 64] }
}

/// Every message of the contract, encoded with fixed keys, a fixed signature and fixed addresses,
/// byte by byte.
fn vectors() -> Vec<(Message, String)> {
    let key = format!("5820 {}", repeat("11", 32));
    let origin = format!("5820 {}", repeat("33", 32));
    let group = format!("5820 {}", repeat("22", 32));
    let signature = format!("5840 {}", repeat("44", 64));
    let member = format!("82 {key} 4161");
    vec![
        (Message::Hello { group: GroupId([0x22; 32]), versions: vec![2] }, format!("83 00 {group} 81 02")),
        (Message::Join { member: joiner() }, format!("85 01 02 03 05 {member}")),
        (Message::ForwardJoin { member: joiner(), hops: 6 }, format!("86 02 02 03 05 {member} 06")),
        (Message::Neighbour { high: true }, "85 03 02 03 05 01".into()),
        (Message::NeighbourAnswer { accepted: false }, "85 04 02 03 05 00".into()),
        (Message::Disconnect, "84 05 02 03 05".into()),
        (Message::Goodbye, "84 06 02 03 05".into()),
        (Message::Credential { origin: ORIGIN, credential: Arc::from(&[0xaa, 0xbb][..]) }, format!("86 07 02 03 05 {origin} 42 aabb")),
        (Message::Signed(signed(Some(c()))), format!("8a 08 02 03 05 {origin} 01 1818 41 63 42 6869 {signature}")),
        (Message::Signed(signed(None)), format!("8a 08 02 03 05 {origin} 01 1818 40 42 6869 {signature}")),
        (
            Message::Names(vec![
                Announcement::Range { origin: ORIGIN, incarnation: 1, first: 1, last: 3 },
                Announcement::Content { origin: ORIGIN, content: c() },
            ]),
            format!("85 09 02 03 05 82 85 00 {origin} 01 01 03 83 01 {origin} 41 63"),
        ),
        (
            Message::Want { origin: ORIGIN, selector: Selector::Name { incarnation: 1, sequence: 2 }, graft: true },
            format!("87 0a 02 03 05 {origin} 83 00 01 02 01"),
        ),
        (Message::Prune { origin: ORIGIN }, format!("85 0b 02 03 05 {origin}")),
        (Message::Gone { origin: ORIGIN, selector: Selector::Content(c()) }, format!("86 0c 02 03 05 {origin} 82 01 41 63")),
        (Message::Direct(Arc::from(&b"hi"[..])), "85 0d 02 03 05 42 6869".into()),
    ]
}

/// Each vector encodes to its bytes and decodes back, with the version and the hop pair for all but
/// the hello.
#[test]
fn every_message_matches_its_vector() {
    for (message, expected) in vectors() {
        let encoded = encode(&message, 2, HOP);
        assert_eq!(encoded, unhex(&expected), "{:?}", message.kind());
        let hello = message.kind() == Kind::Hello;
        let decoded = Decoded { message, version: (!hello).then_some(2), hop: (!hello).then_some(HOP) };
        assert_eq!(decode(&encoded), Ok(decoded));
    }
}

/// The bytes a message's origin signs, against a fixed vector: the context, then the encoding.
#[test]
fn the_signed_bytes_match_their_vector() {
    let bytes = signed_bytes(GroupId([0x22; 32]), ORIGIN, 1, 24, Some(&c()), b"hi");
    let mut expected = b"egregora message v1".to_vec();
    expected.extend(unhex(&format!("86 5820 {} 5820 {} 01 1818 41 63 42 6869", repeat("22", 32), repeat("33", 32))));
    assert_eq!(bytes, expected);
    let none = signed_bytes(GroupId([0x22; 32]), ORIGIN, 1, 24, None, b"hi");
    assert_eq!(none[none.len() - 4], 0x40, "no content name is an empty byte string");
}

/// The non-shortest form of every message's first head is refused, as is a longer version.
#[test]
fn a_longer_head_is_refused() {
    for (message, _) in vectors() {
        let mut encoded = encode(&message, 2, HOP);
        let count = encoded[0] & 0x1f;
        encoded.splice(0..1, [0x98, count]);
        let error = decode(&encoded).unwrap_err();
        assert_eq!(error.cause, Cause::NotShortest { value: u64::from(count) }, "{:?}", message.kind());
    }
    let error = decode(&unhex("85 03 18 02 03 05 01")).unwrap_err();
    assert_eq!((error.kind, error.offset, error.cause), (Kind::Neighbour, 2, Cause::NotShortest { value: 2 }));
}

/// Every other broken form is refused, naming the type and the rule.
#[test]
fn broken_messages_are_refused() {
    let hop = |field| Cause::OutOfBound { field, found: 0, bound: "1 or more" };
    let cases: Vec<(&str, Kind, Cause)> = vec![
        ("9f 03 02 03 05 01 ff", Kind::Unknown, Cause::Indefinite),
        ("a5 03 02 03 05 01", Kind::Unknown, Cause::MajorType { expected: ARRAY, found: 5 }),
        ("86 03 02 03 05 01 00", Kind::Neighbour, Cause::Count { expected: 5, found: 6 }),
        ("85 0e 02 03 05 01", Kind::Unknown, Cause::UnknownType { found: 14 }),
        ("85 03 02 03 05 02", Kind::Neighbour, Cause::OutOfBound { field: "priority", found: 2, bound: "0 or 1" }),
        ("85 03 02 03 05 01 00", Kind::Neighbour, Cause::Trailing { found: 1 }),
        ("85 03 02 03", Kind::Neighbour, Cause::Truncated),
        ("83 00 5801 22 81 02", Kind::Hello, Cause::NotShortest { value: 1 }),
        ("83 00 41 22 81 02", Kind::Hello, Cause::OutOfBound { field: "group", found: 1, bound: "32 bytes" }),
        ("84 05 02 03 61", Kind::Disconnect, Cause::MajorType { expected: UNSIGNED, found: 3 }),
        ("85 04 02 03 05 1c", Kind::NeighbourAnswer, Cause::Reserved { info: 28 }),
        ("84 05 02 00 05", Kind::Disconnect, hop("incarnation of the hop")),
        ("84 06 02 03 00", Kind::Goodbye, hop("count of the hop")),
    ];
    for (bytes, kind, cause) in cases {
        let error = decode(&unhex(bytes)).unwrap_err();
        assert_eq!((error.kind, error.cause), (kind, cause), "{bytes}");
    }
}

/// A walk over 6 hops, an address over 256 bytes, and versions out of order, repeated, none or
/// more than eight are each refused.
#[test]
fn fields_of_the_views_out_of_their_bound_are_refused() {
    let walk = encode(&Message::ForwardJoin { member: joiner(), hops: 7 }, 2, HOP);
    assert_eq!(decode(&walk).unwrap_err().cause, Cause::OutOfBound { field: "hops left", found: 7, bound: "0 to 6" });

    let mut long = encode(&Message::Join { member: joiner() }, 2, HOP);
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
        let hello = encode(&Message::Hello { group, versions }, 0, Hop::default());
        assert_eq!(decode(&hello).unwrap_err().cause, cause);
    }
}

/// A frame of no name or 65, a range backwards or 1024 long, a content name of 65 bytes, a
/// signature of 63 bytes, an empty credential, a sequence 0 and a form 2 are each refused, naming
/// the field.
#[test]
fn fields_of_messages_out_of_their_bound_are_refused() {
    let origin = format!("5820 {}", repeat("33", 32));
    let range = format!("85 00 {origin} 01 01 01");
    let cases: Vec<(String, Cause)> = vec![
        ("85 09 02 03 05 80".into(), Cause::OutOfBound { field: "count of names", found: 0, bound: "1 to 64" }),
        (format!("85 09 02 03 05 98 41 {}", range.repeat(65)), Cause::OutOfBound { field: "count of names", found: 65, bound: "1 to 64" }),
        (
            format!("85 09 02 03 05 81 85 00 {origin} 01 03 02"),
            Cause::OutOfBound { field: "last sequence", found: 2, bound: "the first sequence to 1023 after it" },
        ),
        (
            format!("85 09 02 03 05 81 85 00 {origin} 01 01 1904 01"),
            Cause::OutOfBound { field: "last sequence", found: 1025, bound: "the first sequence to 1023 after it" },
        ),
        (
            format!("86 0c 02 03 05 {origin} 82 01 5841 {}", repeat("63", 65)),
            Cause::OutOfBound { field: "content name", found: 65, bound: "1 to 64 bytes" },
        ),
        (
            format!("8a 08 02 03 05 {origin} 01 01 40 40 583f {}", repeat("44", 63)),
            Cause::OutOfBound { field: "signature", found: 63, bound: "64 bytes" },
        ),
        (format!("86 07 02 03 05 {origin} 40"), Cause::OutOfBound { field: "credential", found: 0, bound: "1 to 16 KiB" }),
        (
            format!("8a 08 02 03 05 {origin} 01 00 40 40 5840 {}", repeat("44", 64)),
            Cause::OutOfBound { field: "sequence", found: 0, bound: "1 or more" },
        ),
        ("85 0b 02 03 05 41 33".to_string(), Cause::OutOfBound { field: "origin", found: 1, bound: "32 bytes" }),
        (format!("86 0c 02 03 05 {origin} 82 02 41 63"), Cause::OutOfBound { field: "form", found: 2, bound: "0 or 1" }),
        (format!("86 0c 02 03 05 {origin} 83 01 41 63"), Cause::Count { expected: 2, found: 3 }),
    ];
    for (bytes, cause) in cases {
        assert_eq!(decode(&unhex(&bytes)).unwrap_err().cause, cause, "{bytes}");
    }
}

/// A frame of names over 16 KiB, and any bytes over 64 KiB, are refused before a byte past their
/// type is read.
#[test]
fn messages_over_their_bound_are_refused_unread() {
    let mut frame = unhex("85 09");
    frame.resize(FRAME_BYTES + 1, 0xff);
    let error = decode(&frame).unwrap_err();
    assert_eq!(error.cause, Cause::OutOfBound { field: "frame of names", found: 16_385, bound: "16 KiB" });
    let error = decode(&vec![0xff; MAX_MESSAGE + 1]).unwrap_err();
    assert_eq!(error, Error { kind: Kind::Unknown, offset: 0, cause: Cause::TooLarge { size: 65_537, limit: 65_536 } });
}

/// The largest body fits a message with every field at its largest.
#[test]
fn the_largest_body_fits_a_message() {
    let mut message = signed(Content::new(&[0x63; MAX_CONTENT]));
    message.body = Arc::from(vec![0; MAX_BODY]);
    message.incarnation = u64::MAX;
    message.sequence = u64::MAX;
    let encoded = encode(&Message::Signed(message), 2, Hop { incarnation: u64::MAX, count: u64::MAX });
    assert!(encoded.len() <= MAX_MESSAGE, "{} bytes", encoded.len());
    assert!(decode(&encoded).is_ok());
}

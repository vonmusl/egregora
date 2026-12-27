//! The links keep the contract (`specs/001-links` FR-002, FR-007 to FR-010; tasks T017, T018,
//! T041, T050).

use crate::contract::{CloseReason, GroupId, TimerKind};
use crate::core::GroupEvent;
use crate::core::links::{HELLO_DEADLINE, MAX_LINKS};
use crate::testing::{Bench, GROUP, closes, events, key, member, sent};
use crate::wire::{self, Cause, Hop, Kind, MAX_MESSAGE, Message};

/// The close of a broken message, naming its type and its rule.
fn malformed(kind: Kind, cause: Cause) -> CloseReason {
    CloseReason::Malformed { error: wire::Error { kind, offset: 0, cause } }
}

/// A link without its peer's key, or with this member's own, is closed — waiting for a hello, or
/// dialed by a group, which tells the application.
#[test]
fn a_link_without_a_peer_key_or_with_the_own_key_closes() {
    let mut bench = Bench::joined(|config| config.contacts = vec![member(5)]);
    bench.take();
    let anonymous = bench.open(None, &member(9).address, false);
    let mirror = bench.open(Some(key(100)), &member(9).address, false);
    let dialed = bench.open(None, &member(5).address, true);
    let actions = bench.take();
    assert_eq!(
        closes(&actions),
        vec![(anonymous, CloseReason::NoPeerKey), (mirror, CloseReason::OwnKey), (dialed, CloseReason::NoPeerKey)]
    );
    let refused = GroupEvent::LinkRefused { peer: None, address: member(5).address, reason: CloseReason::NoPeerKey };
    assert!(events(&actions).contains(&refused));
}

/// Two members that dial each other at once keep the link the greater key dialed: here the peer's.
/// The join waiting on the bench's own dial goes on the kept link.
#[test]
fn crossed_dials_keep_the_greater_keys_dial() {
    let mut bench = Bench::joined(|config| config.contacts = vec![member(150)]);
    bench.take();
    let theirs = bench.inbound(150);
    let ours = bench.open(Some(key(150)), &member(150).address, true);
    let actions = bench.take();
    assert_eq!(closes(&actions), vec![(ours, CloseReason::Duplicate)]);
    assert_eq!(sent(&actions, theirs), vec![Message::Hello { group: GROUP, versions: vec![2] }, Message::Join { member: member(100) }]);
}

/// The same, where the bench's key is the greater: its own dial stays.
#[test]
fn crossed_dials_keep_the_own_dial_when_its_key_is_greater() {
    let mut bench = Bench::joined(|config| config.contacts = vec![member(50)]);
    bench.take();
    let theirs = bench.inbound(50);
    let ours = bench.open(Some(key(50)), &member(50).address, true);
    let actions = bench.take();
    assert_eq!(closes(&actions), vec![(theirs, CloseReason::Duplicate)]);
    assert_eq!(sent(&actions, ours), vec![Message::Hello { group: GROUP, versions: vec![2] }]);
}

/// A member that dials again while its older link is still open here keeps the newer.
#[test]
fn a_member_that_dials_again_keeps_the_newer_link() {
    let mut bench = Bench::joined(|_| {});
    let older = bench.inbound(60);
    let newer = bench.inbound(60);
    assert_eq!(closes(&bench.take()), vec![(older, CloseReason::Duplicate)]);
    bench.send(newer, Message::Neighbour { high: true });
    assert_eq!(sent(&bench.take(), newer), vec![Message::NeighbourAnswer { accepted: true }]);
}

/// A hello for another group, no version in common, no hello in time, broken versions, anything
/// before the hello, a second hello and another version each close the link, naming the cause.
#[test]
fn hellos_that_do_not_agree_close_the_link() {
    let other = GroupId([8; 32]);
    let mut bench = Bench::joined(|config| config.contacts = vec![member(5)]);
    bench.take();

    let stranger = bench.open(Some(key(9)), &member(9).address, false);
    bench.hello(stranger, other);
    let versionless = bench.open(Some(key(10)), &member(10).address, false);
    bench.send(versionless, Message::Hello { group: GROUP, versions: vec![3, 4] });
    let unordered = bench.open(Some(key(11)), &member(11).address, false);
    bench.bytes(unordered, wire::encode(&Message::Hello { group: GROUP, versions: vec![2, 1] }, 0, Hop::default()));
    let silent = bench.open(Some(key(12)), &member(12).address, false);
    bench.fire(TimerKind::Hello(silent));
    let early = bench.open(Some(key(13)), &member(13).address, false);
    bench.send(early, Message::Goodbye);
    let twice = bench.inbound(14);
    bench.hello(twice, GROUP);
    let versioned = bench.inbound(15);
    bench.bytes(versioned, wire::encode(&Message::Neighbour { high: true }, 3, Hop { incarnation: 1, count: 1 }));
    let dialed = bench.open(Some(key(5)), &member(5).address, true);
    bench.hello(dialed, other);

    let unordered_error = wire::Error { kind: Kind::Hello, offset: 38, cause: Cause::Unordered };
    assert_eq!(
        closes(&bench.take()),
        vec![
            (stranger, CloseReason::OtherGroup { theirs: other }),
            (versionless, CloseReason::NoCommonVersion { ours: vec![2], theirs: vec![3, 4] }),
            (unordered, CloseReason::Malformed { error: unordered_error }),
            (silent, CloseReason::HelloDeadline { limit_ms: HELLO_DEADLINE }),
            (early, malformed(Kind::Goodbye, Cause::OutOfOrder)),
            (twice, malformed(Kind::Hello, Cause::OutOfOrder)),
            (versioned, malformed(Kind::Neighbour, Cause::Version { agreed: 2, found: 3 })),
            (dialed, CloseReason::OtherGroup { theirs: other }),
        ]
    );
}

/// A dialed link whose hello does not come within its deadline closes, and the group says so.
#[test]
fn a_dialed_link_without_a_hello_closes_at_the_deadline() {
    let mut bench = Bench::joined(|config| config.contacts = vec![member(5)]);
    bench.take();
    let link = bench.open(Some(key(5)), &member(5).address, true);
    bench.now = HELLO_DEADLINE;
    bench.fire(TimerKind::Hello(link));
    let actions = bench.take();
    let reason = CloseReason::HelloDeadline { limit_ms: HELLO_DEADLINE };
    assert_eq!(closes(&actions), vec![(link, reason.clone())]);
    assert!(events(&actions).contains(&GroupEvent::LinkRefused { peer: Some(key(5)), address: member(5).address, reason }));
}

/// A message over 64 KiB closes its link before a byte is decoded, broken bytes close theirs
/// naming the type, and every other link goes on (001 SC-005).
#[test]
fn an_oversized_or_broken_message_closes_its_link_and_no_other() {
    let mut bench = Bench::joined(|_| {});
    let large = bench.inbound(1);
    let broken = bench.inbound(2);
    let fine = bench.inbound(3);
    bench.take();
    bench.bytes(large, vec![0; MAX_MESSAGE + 1]);
    bench.bytes(broken, vec![0x85, 0x03, 0x02]);
    bench.send(fine, Message::Neighbour { high: true });
    let actions = bench.take();
    let truncated = wire::Error { kind: Kind::Neighbour, offset: 3, cause: Cause::Truncated };
    assert_eq!(
        closes(&actions),
        vec![
            (large, CloseReason::TooLarge { size: MAX_MESSAGE + 1, limit: MAX_MESSAGE }),
            (broken, CloseReason::Malformed { error: truncated }),
        ]
    );
    assert_eq!(sent(&actions, fine), vec![Message::NeighbourAnswer { accepted: true }]);
}

/// A link may send 64 messages of the views in a burst — its hello not among them — and 64 a second
/// after: the rest is dropped and counted, with no timer.
#[test]
fn a_link_above_its_rate_is_dropped_and_counted() {
    let mut bench = Bench::joined(|_| {});
    let link = bench.inbound(1);
    for _ in 0..64 {
        bench.send(link, Message::NeighbourAnswer { accepted: false });
    }
    assert_eq!(bench.router.counts(GROUP).unwrap().dropped_messages, 0);
    bench.send(link, Message::NeighbourAnswer { accepted: false });
    assert_eq!(bench.router.counts(GROUP).unwrap().dropped_messages, 1);
    bench.now += 1_000;
    for _ in 0..64 {
        bench.send(link, Message::NeighbourAnswer { accepted: false });
    }
    bench.send(link, Message::Neighbour { high: true });
    assert_eq!(bench.router.counts(GROUP).unwrap().dropped_messages, 2);
    assert!(closes(&bench.take()).is_empty());
}

/// A link that opens while the group holds 64 is closed and counted.
#[test]
fn a_group_holds_at_most_64_links() {
    let mut bench = Bench::joined(|_| {});
    for n in 1..=MAX_LINKS as u8 {
        bench.inbound(n);
    }
    assert!(closes(&bench.take()).is_empty());
    let over = bench.inbound(65);
    assert_eq!(closes(&bench.take()), vec![(over, CloseReason::TooManyLinks { limit: MAX_LINKS })]);
    assert_eq!(bench.router.counts(GROUP).unwrap().refused_links, 1);
}

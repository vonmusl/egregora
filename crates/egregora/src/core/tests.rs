//! A group's links carry its messages (`specs/001-links` FR-010, FR-015, FR-016;
//! `specs/003-messages` FR-008, FR-009, FR-011, FR-012; research R7, R11, R12 of 003).

use crate::contract::{CloseReason, TimerKind};
use crate::core::links::{LANE, LANE_BYTES};
use crate::testing::{Bench, GROUP, closes, key, sent, sent_bytes, timers};
use crate::wire::{self, Announcement, Cause, Hop, Kind, Message, Selector};

/// The close of a link whose hop pair does not follow its last.
fn broken_hop(kind: Kind, found: Hop, after: Hop) -> CloseReason {
    CloseReason::Malformed { error: wire::Error { kind, offset: 0, cause: Cause::Hop { found, after } } }
}

/// The sequences of the bodies in `messages`, in order.
fn sequences(messages: &[Message]) -> Vec<u64> {
    messages
        .iter()
        .filter_map(|message| match message {
            Message::Signed(signed) => Some(signed.sequence),
            _ => None,
        })
        .collect()
}

/// Each message after the hello follows its link's last hop pair: a growing count passes; a count
/// that does not grow, a zero, or an incarnation below one heard from the same member on an earlier
/// link closes the link, naming the pair (001 FR-015).
#[test]
fn a_hop_pair_that_does_not_follow_closes_the_link() {
    let mut bench = Bench::joined(|_| {});
    let fine = bench.neighbour(1);
    bench.send(fine, Message::Prune { origin: key(9) });
    assert!(closes(&bench.take()).is_empty());

    let still = bench.inbound(2);
    bench.bytes(still, wire::encode(&Message::Prune { origin: key(9) }, 2, Hop { incarnation: 1, count: 1_000 }));
    bench.bytes(still, wire::encode(&Message::Prune { origin: key(9) }, 2, Hop { incarnation: 1, count: 1_000 }));
    let same = Hop { incarnation: 1, count: 1_000 };
    assert_eq!(closes(&bench.take()), vec![(still, broken_hop(Kind::Prune, same, same))]);

    let zero = bench.inbound(3);
    bench.bytes(zero, wire::encode(&Message::Prune { origin: key(9) }, 2, Hop { incarnation: 1, count: 0 }));
    let closed = closes(&bench.take());
    assert!(matches!(closed.as_slice(), [(link, CloseReason::Malformed { .. })] if *link == zero), "{closed:?}");

    let first = bench.inbound(4);
    bench.bytes(first, wire::encode(&Message::Prune { origin: key(9) }, 2, Hop { incarnation: 5, count: 2_000 }));
    let second = bench.inbound(4);
    bench.bytes(second, wire::encode(&Message::Prune { origin: key(9) }, 2, Hop { incarnation: 4, count: 3_000 }));
    let closed = closes(&bench.take());
    let lower = broken_hop(Kind::Prune, Hop { incarnation: 4, count: 3_000 }, Hop { incarnation: 5, count: 0 });
    assert_eq!(closed, vec![(first, CloseReason::Duplicate), (second, lower)]);
}

/// The rate bounds the views' messages alone: a neighbour may send the messages of the group's
/// messages beyond it (001 FR-010).
#[test]
fn the_rate_bounds_the_views_messages_alone() {
    let mut bench = Bench::joined(|_| {});
    let link = bench.neighbour(1);
    for _ in 0..200 {
        bench.send(link, Message::Prune { origin: key(9) });
    }
    assert_eq!(bench.router.counts(GROUP).unwrap().dropped_messages, 0);
    assert!(closes(&bench.take()).is_empty());
}

/// A link the network layer refused messages on for being full keeps them, and what comes after,
/// in order, until it says it takes more; then hands them over (001 FR-016).
#[test]
fn a_full_link_keeps_its_messages_in_order() {
    let mut bench = Bench::joined(|_| {});
    let link = bench.neighbour(1);
    bench.take();
    bench.publish(b"one");
    let refused = sent_bytes(&bench.take(), link);
    assert_eq!(sequences(&refused.iter().map(|bytes| wire::decode(bytes).unwrap().message).collect::<Vec<_>>()), vec![1]);
    bench.full(link, refused);
    bench.publish(b"two");
    assert!(sent(&bench.take(), link).is_empty());

    bench.ready(link);
    assert_eq!(sequences(&sent(&bench.take(), link)), vec![1, 2]);
    bench.publish(b"three");
    assert_eq!(sequences(&sent(&bench.take(), link)), vec![3]);
}

/// Past the lane's bound, a body waits as its name, sent in a frame once the link takes more; any
/// other message closes the link as stuck (001 FR-016; 003 FR-009).
#[test]
fn a_lane_past_its_bound_names_its_bodies_or_closes() {
    let mut bench = Bench::joined(|_| {});
    let link = bench.neighbour(1);
    bench.take();
    bench.full(link, Vec::new());
    for _ in 0..=LANE {
        bench.publish(b"x");
    }
    assert!(sent(&bench.take(), link).is_empty());
    assert_eq!(bench.router.counts(GROUP).unwrap().messages.bodies_named, 1);

    bench.ready(link);
    let messages = sent(&bench.take(), link);
    assert_eq!(sequences(&messages).len(), LANE);
    let last = LANE as u64 + 1;
    let name = Announcement::Range { origin: crate::testing::member(100).key, incarnation: 1, first: last, last };
    assert_eq!(messages.last(), Some(&Message::Names(vec![name])));

    bench.full(link, Vec::new());
    for _ in 0..LANE {
        bench.publish(b"x");
    }
    bench.direct(key(1), b"to you").unwrap();
    let closed = closes(&bench.take());
    let stuck = |reason: &CloseReason| {
        matches!(reason, CloseReason::Stuck { waiting: LANE, limit_messages: LANE, limit_bytes: LANE_BYTES, bytes } if *bytes <= LANE_BYTES)
    };
    assert!(matches!(closed.as_slice(), [(closed, reason)] if *closed == link && stuck(reason)), "{closed:?}");
    assert!(!bench.active().contains(&key(1)), "the views dropped the neighbour");
}

/// The group's one timer is set at the earliest deadline of its waits, set again only when that
/// moves earlier, and set anew once it fires and waits remain (003 FR-011, FR-012).
#[test]
fn the_one_timer_follows_the_earliest_deadline() {
    let mut bench = Bench::joined(|_| {});
    let (two, _three) = (bench.neighbour(2), bench.neighbour(3));
    bench.take();
    let name = |sequence| Announcement::Range { origin: key(9), incarnation: 1, first: sequence, last: sequence };
    bench.send(two, Message::Names(vec![name(1)]));
    let spread = TimerKind::Spread(GROUP);
    let set: Vec<u64> = timers(&bench.take()).into_iter().filter(|(_, what)| *what == spread).map(|(at, _)| at).collect();
    assert_eq!(set, vec![1_000], "no round-trip time: a second");

    bench.now = 10;
    bench.send(two, Message::Names(vec![name(2)]));
    assert!(timers(&bench.take()).iter().all(|(_, what)| *what != spread), "a later deadline sets no timer");

    bench.now = 1_000;
    bench.fire(spread);
    let actions = bench.take();
    let want = Message::Want { origin: key(9), selector: Selector::Name { incarnation: 1, sequence: 1 }, graft: true };
    assert!(sent(&actions, two).contains(&want), "{:?}", sent(&actions, two));
    assert!(timers(&actions).iter().any(|(at, what)| *what == spread && *at > 1_000));
}

/// A neighbour's messages of the group reach its messages, and the views' reach the views: a frame
/// of names from a member that is no neighbour is dropped and counted (003 FR-008).
#[test]
fn only_neighbours_are_heard() {
    let mut bench = Bench::joined(|_| {});
    let stranger = bench.inbound(5);
    bench.take();
    bench.send(stranger, Message::Prune { origin: key(9) });
    assert_eq!(bench.router.counts(GROUP).unwrap().messages.not_neighbour, 1);
}

/// A group the member left refuses every call of its messages, naming the group (003 FR-001,
/// FR-014, FR-018).
#[test]
fn a_group_left_refuses_its_calls() {
    let mut bench = Bench::joined(|_| {});
    let mut random = crate::random::Seeded::new(1);
    bench.router.leave(0, &mut random, GROUP).unwrap();
    let signer = crate::testing::Throwaway::new(100);
    let published = bench.router.publish(0, &mut random, GROUP, &signer, b"late".to_vec(), None);
    assert_eq!(published, Err(crate::messages::PublishError::NotJoined { group: GROUP }));
    assert_eq!(bench.direct(key(2), b"late"), Err(crate::messages::SendToError::NotJoined { group: GROUP }));
    let refused = crate::core::JoinError::NotJoined { group: GROUP };
    assert_eq!(bench.router.credential(0, &mut random, GROUP, None), Err(refused.clone()));
    assert_eq!(bench.router.judge_again(0, &mut random, GROUP), Err(refused));
}

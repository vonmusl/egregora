//! The views keep `specs/002-views` (tasks T022, T027, T031, T048).

use crate::contract::{CloseReason, TimerKind};
use crate::core::{Dropped, GroupEvent};
use crate::testing::{Bench, GROUP, closes, dials, events, key, member, sent, sent_all, timers};
use crate::views::{ANSWER_DEADLINE, Cause, Error, MAX_FAILURES, Operation};
use crate::wire::{self, Kind, Message};

/// Contacts are dialed in order, one at a time, until one accepts; the joiner sends its join only
/// once the network layer proved the contact's key and the hellos agreed (FR-001, FR-008).
#[test]
fn contacts_are_dialed_in_order_until_one_accepts() {
    let mut bench = Bench::joined(|config| config.contacts = vec![member(5), member(6)]);
    assert_eq!(dials(&bench.take()), vec![member(5).address]);
    bench.dial_failed(&member(5).address);
    let actions = bench.take();
    assert_eq!(dials(&actions), vec![member(6).address]);
    let failed = Error { operation: Operation::Join, member: member(5), cause: Cause::Dial { cause: "refused".into() } };
    assert!(events(&actions).contains(&GroupEvent::Failed(failed)));
    let link = bench.open(Some(key(6)), &member(6).address, true);
    assert_eq!(sent(&bench.take(), link), vec![Message::Hello { group: GROUP, versions: vec![1] }]);
    bench.hello(link, GROUP);
    assert_eq!(sent(&bench.take(), link), vec![Message::Join { member: member(100) }]);
    bench.send(link, Message::NeighbourAnswer { accepted: true });
    assert!(events(&bench.take()).contains(&GroupEvent::NeighbourTaken(member(6))));
    assert_eq!(bench.active(), vec![key(6)]);
}

/// When no contact answers, the application is told and the contacts are tried again after a
/// back-off that doubles (FR-001).
#[test]
fn no_contact_answering_is_told_and_retried() {
    let mut bench = Bench::joined(|config| config.contacts = vec![member(5)]);
    bench.take();
    bench.dial_failed(&member(5).address);
    let actions = bench.take();
    assert!(events(&actions).contains(&GroupEvent::NoContactAnswered { contacts: 1, retry_in_ms: 1_000 }));
    assert!(timers(&actions).contains(&(1_000, TimerKind::Contacts(GROUP))));
    bench.now = 1_000;
    bench.fire(TimerKind::Contacts(GROUP));
    assert_eq!(dials(&bench.take()), vec![member(5).address]);
    bench.dial_failed(&member(5).address);
    let actions = bench.take();
    assert!(events(&actions).contains(&GroupEvent::NoContactAnswered { contacts: 1, retry_in_ms: 2_000 }));
}

/// A contact takes the joiner, answers it, and sends one walk fewer than its active view holds,
/// spread over its other neighbours; a full one first drops a neighbour, handing it the joiner's
/// walk at its end (FR-001, FR-002).
#[test]
fn a_join_is_answered_and_walks_on() {
    let mut bench = Bench::joined(|config| config.active = 4);
    let first: Vec<_> = (1..=3).map(|n| bench.neighbour(n)).collect();
    bench.take();
    let joiner = bench.inbound(9);
    bench.send(joiner, Message::Join { member: member(9) });
    let actions = bench.take();
    assert_eq!(sent(&actions, joiner), vec![Message::Hello { group: GROUP, versions: vec![1] }, Message::NeighbourAnswer { accepted: true }]);
    for link in &first {
        assert_eq!(sent(&actions, *link), vec![Message::ForwardJoin { member: member(9), hops: 6 }]);
    }
    assert_eq!(bench.active().len(), 4);

    let late = bench.inbound(10);
    bench.send(late, Message::Join { member: member(10) });
    let actions = bench.take();
    let dropped: Vec<_> = closes(&actions).into_iter().filter(|(_, reason)| *reason == CloseReason::Disconnected).collect();
    assert_eq!(dropped.len(), 1);
    let (victim, _) = dropped[0];
    assert_eq!(
        sent(&actions, victim),
        vec![Message::ForwardJoin { member: member(10), hops: 0 }, Message::Disconnect]
    );
    let walks = sent_all(&actions).into_iter().filter(|(_, m)| *m == Message::ForwardJoin { member: member(10), hops: 6 }).count();
    assert_eq!(walks, 3);
    assert_eq!(bench.active().len(), 4);
    assert_eq!(bench.reserve().len(), 1);
}

/// A join naming another member than the link's peer closes the link.
#[test]
fn a_join_for_someone_else_closes_the_link() {
    let mut bench = Bench::joined(|_| {});
    let link = bench.inbound(9);
    bench.send(link, Message::Join { member: member(8) });
    let error = wire::Error { kind: Kind::Join, offset: 0, cause: wire::Cause::NotThePeer };
    assert_eq!(closes(&bench.take()), vec![(link, CloseReason::Malformed { error })]);
}

/// A walk three hops from its end keeps the joiner in the reserve and walks on to another
/// neighbour; at its end it takes the joiner, dialing it and asking with low priority; a walk from
/// a non-neighbour, or one reaching a neighbour of the joiner at its last hop, goes no further
/// (FR-001, FR-003).
#[test]
fn walks_end_with_a_take() {
    let mut bench = Bench::joined(|_| {});
    let links: Vec<_> = (1..=3).map(|n| bench.neighbour(n)).collect();
    bench.take();
    bench.send(links[0], Message::ForwardJoin { member: member(9), hops: 3 });
    let actions = bench.take();
    assert_eq!(bench.reserve(), vec![key(9)]);
    let onward: Vec<_> = sent_all(&actions).into_iter().filter(|(_, m)| matches!(m, Message::ForwardJoin { .. })).collect();
    assert_eq!(onward.len(), 1);
    assert_ne!(onward[0].0, links[0]);
    assert_eq!(onward[0].1, Message::ForwardJoin { member: member(9), hops: 2 });

    bench.send(links[0], Message::ForwardJoin { member: member(8), hops: 1 });
    assert_eq!(dials(&bench.take()), vec![member(8).address]);
    let take = bench.open(Some(key(8)), &member(8).address, true);
    bench.hello(take, GROUP);
    assert_eq!(sent(&bench.take(), take), vec![Message::Hello { group: GROUP, versions: vec![1] }, Message::Neighbour { high: false }]);
    bench.send(take, Message::NeighbourAnswer { accepted: true });
    assert!(bench.active().contains(&key(8)));

    let stranger = bench.inbound(7);
    bench.send(stranger, Message::ForwardJoin { member: member(6), hops: 1 });
    bench.send(links[0], Message::ForwardJoin { member: member(2), hops: 0 });
    let actions = bench.take();
    assert!(dials(&actions).is_empty());
    assert!(sent_all(&actions).iter().all(|(_, m)| !matches!(m, Message::ForwardJoin { .. })));
}

/// High priority is always accepted, a full view dropping a neighbour for it; low priority only
/// with room, and a refused member is kept in the reserve (FR-002 to FR-004).
#[test]
fn requests_are_taken_by_priority() {
    let mut bench = Bench::joined(|config| config.active = 2);
    bench.neighbour(1);
    bench.neighbour(2);
    bench.take();
    let low = bench.inbound(3);
    bench.send(low, Message::Neighbour { high: false });
    let actions = bench.take();
    assert_eq!(sent(&actions, low), vec![Message::Hello { group: GROUP, versions: vec![1] }, Message::NeighbourAnswer { accepted: false }]);
    assert_eq!(closes(&actions), vec![(low, CloseReason::Refused)]);
    assert_eq!(bench.reserve(), vec![key(3)]);

    let high = bench.inbound(4);
    bench.send(high, Message::Neighbour { high: true });
    let actions = bench.take();
    assert!(sent(&actions, high).contains(&Message::NeighbourAnswer { accepted: true }));
    assert!(bench.active().contains(&key(4)));
    assert_eq!(bench.active().len(), 2);
    let dropped = events(&actions).into_iter().find_map(|event| match event {
        GroupEvent::NeighbourDropped { member, why: Dropped::MadeRoom } => Some(member.key),
        _ => None,
    });
    let dropped = dropped.unwrap();
    assert!(bench.reserve().contains(&dropped));

    let mut roomy = Bench::joined(|config| config.active = 4);
    roomy.neighbour(1);
    let asker = roomy.inbound(5);
    roomy.send(asker, Message::Neighbour { high: false });
    assert!(sent(&roomy.take(), asker).contains(&Message::NeighbourAnswer { accepted: true }));
}

/// A lost neighbour is asked again first — it lost a neighbour too —, and with high priority when
/// no neighbour is left (FR-004).
#[test]
fn a_lost_neighbour_is_asked_first_and_high_when_alone() {
    let mut bench = Bench::joined(|config| config.active = 2);
    let one = bench.neighbour(1);
    bench.neighbour(2);
    bench.router.contacts(0, &mut crate::random::Seeded::new(1), GROUP, vec![member(5)]).unwrap();
    assert!(dials(&bench.take()).is_empty());
    bench.closed(one, CloseReason::Network("reset".into()));
    assert_eq!(dials(&bench.take()), vec![member(1).address]);
    let again = bench.open(Some(key(1)), &member(1).address, true);
    bench.hello(again, GROUP);
    assert_eq!(sent(&bench.take(), again).last(), Some(&Message::Neighbour { high: false }));

    let mut alone = Bench::joined(|_| {});
    let only = alone.neighbour(1);
    alone.take();
    alone.closed(only, CloseReason::Network("reset".into()));
    assert_eq!(dials(&alone.take()), vec![member(1).address]);
    let again = alone.open(Some(key(1)), &member(1).address, true);
    alone.hello(again, GROUP);
    assert_eq!(sent(&alone.take(), again).last(), Some(&Message::Neighbour { high: true }));
}

/// A request unanswered within 5 s is refused: its link closes, and the next member is asked
/// (FR-004).
#[test]
fn an_unanswered_request_counts_as_refused() {
    let mut bench = Bench::joined(|_| {});
    bench.neighbour(1);
    bench.router.contacts(0, &mut crate::random::Seeded::new(1), GROUP, vec![member(5), member(6)]).unwrap();
    let first = dials(&bench.take())[0].clone();
    let asked = if first == member(5).address { 5 } else { 6 };
    let link = bench.open(Some(key(asked)), &first, true);
    bench.hello(link, GROUP);
    let actions = bench.take();
    assert_eq!(sent(&actions, link).last(), Some(&Message::Neighbour { high: false }));
    assert!(timers(&actions).contains(&(ANSWER_DEADLINE, TimerKind::Answer(link))));
    bench.now = ANSWER_DEADLINE;
    bench.fire(TimerKind::Answer(link));
    let actions = bench.take();
    assert_eq!(closes(&actions), vec![(link, CloseReason::NoAnswer { limit_ms: ANSWER_DEADLINE })]);
    let failed = Error { operation: Operation::Ask, member: member(asked), cause: Cause::NoAnswer { limit_ms: ANSWER_DEADLINE } };
    assert!(events(&actions).contains(&GroupEvent::Failed(failed)));
    let other = if asked == 5 { 6 } else { 5 };
    assert_eq!(dials(&actions), vec![member(other).address]);
}

/// A member whose dial fails waits 1 s, then twice as long each time, and leaves the reserve
/// after 5 failures in a row; no one is dialed while the active view is full (FR-005, FR-006).
#[test]
fn failed_dials_back_off_and_end_in_a_drop() {
    let mut bench = Bench::joined(|_| {});
    bench.neighbour(1);
    bench.router.contacts(0, &mut crate::random::Seeded::new(1), GROUP, vec![member(5)]).unwrap();
    assert_eq!(dials(&bench.take()), vec![member(5).address]);
    let mut redials = Vec::new();
    for failure in 1..=MAX_FAILURES {
        bench.dial_failed(&member(5).address);
        let actions = bench.take();
        if failure == MAX_FAILURES {
            let dropped = GroupEvent::ReserveDropped { member: member(5), why: Dropped::Failures { limit: MAX_FAILURES } };
            assert!(events(&actions).contains(&dropped));
            assert!(timers(&actions).is_empty());
            break;
        }
        let (at, what) = timers(&actions)[0];
        assert_eq!(what, TimerKind::Redial(GROUP));
        redials.push(at - bench.now);
        bench.now = at;
        bench.fire(what);
        assert_eq!(dials(&bench.take()), vec![member(5).address]);
    }
    assert_eq!(redials, vec![1_000, 2_000, 4_000, 8_000]);
    assert!(bench.reserve().is_empty());

    let mut full = Bench::joined(|config| config.active = 2);
    full.neighbour(1);
    full.neighbour(2);
    full.router.contacts(0, &mut crate::random::Seeded::new(1), GROUP, vec![member(5)]).unwrap();
    assert!(dials(&full.take()).is_empty());
    assert_eq!(full.reserve(), vec![key(5)]);
}

/// An address whose dial proves another key drops the member from the reserve, and the link
/// closes (FR-003).
#[test]
fn an_address_that_proves_another_key_is_dropped() {
    let mut bench = Bench::joined(|_| {});
    bench.neighbour(1);
    bench.router.contacts(0, &mut crate::random::Seeded::new(1), GROUP, vec![member(5)]).unwrap();
    bench.take();
    let link = bench.open(Some(key(6)), &member(5).address, true);
    let actions = bench.take();
    let dropped = GroupEvent::ReserveDropped { member: member(5), why: Dropped::OtherKey { found: Some(key(6)) } };
    assert!(events(&actions).contains(&dropped));
    assert_eq!(closes(&actions), vec![(link, CloseReason::Unneeded)]);
}

/// The reserve is fed by events alone: a neighbour lost, a neighbour that made room, the contacts
/// given; never by a timer (FR-003).
#[test]
fn the_reserve_is_fed_by_events() {
    let mut bench = Bench::joined(|config| config.active = 2);
    let one = bench.neighbour(1);
    let two = bench.neighbour(2);
    bench.closed(one, CloseReason::Network("reset".into()));
    assert!(bench.reserve().contains(&key(1)));
    bench.send(two, Message::Disconnect);
    assert!(bench.reserve().contains(&key(2)));
    assert!(bench.active().is_empty());
    bench.router.contacts(0, &mut crate::random::Seeded::new(1), GROUP, vec![member(5)]).unwrap();
    assert!(bench.reserve().contains(&key(5)));
    let before = bench.reserve();
    bench.now = 3_600_000;
    bench.fire(TimerKind::Redial(GROUP));
    assert!(before.iter().all(|key| bench.reserve().contains(key)));
}

/// A goodbye drops its sender from the active view, keeps it out of the reserve and closes the
/// link; leaving says goodbye to every neighbour and closes every link (FR-007).
#[test]
fn a_goodbye_is_heard_and_said() {
    let mut bench = Bench::joined(|_| {});
    let one = bench.neighbour(1);
    let two = bench.neighbour(2);
    bench.take();
    bench.send(one, Message::Goodbye);
    let actions = bench.take();
    assert!(events(&actions).contains(&GroupEvent::NeighbourDropped { member: member(1), why: Dropped::Goodbye }));
    assert!(!bench.reserve().contains(&key(1)));
    assert!(closes(&actions).contains(&(one, CloseReason::Goodbye)));

    bench.router.leave(0, &mut crate::random::Seeded::new(1), GROUP).unwrap();
    let actions = bench.take();
    assert_eq!(sent(&actions, two), vec![Message::Goodbye]);
    assert!(closes(&actions).contains(&(two, CloseReason::Goodbye)));
    assert!(bench.router.views(GROUP).is_none());
}

/// Without the adapter's round-trip times, a link's is measured from a request to its answer
/// (`specs/001-links` FR-003).
#[test]
fn a_round_trip_time_is_measured_when_not_declared() {
    let mut bench = Bench::joined(|_| {});
    bench.neighbour(1);
    bench.router.contacts(0, &mut crate::random::Seeded::new(1), GROUP, vec![member(5)]).unwrap();
    bench.take();
    let link = bench.open(Some(key(5)), &member(5).address, true);
    bench.hello(link, GROUP);
    bench.now = 40;
    bench.send(link, Message::NeighbourAnswer { accepted: true });
    assert_eq!(bench.router.measures(link), Some((Some(40), None)));
}

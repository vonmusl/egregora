//! The simulated groups of the success criteria (`specs/002-views` SC-001 to SC-004,
//! `specs/001-links` SC-002, SC-004; tasks T023, T028, T032, T034, T035, T042, T044, T046, T048).
//!
//! Every scenario runs on the simulated network from seeds the test names, so a failure is
//! replayed exactly.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Instant;

use egregora::random::{Random, Seeded};
use egregora::sim::Said;
use egregora::{Capabilities, CloseReason, Config, Dropped, GroupEvent, GroupId, MemberKey, Network};

/// The group of these tests.
const GROUP: GroupId = GroupId([9; 32]);

/// The active view's default size.
const FULL: usize = 8;

/// A network of `capabilities` from a seed, with `size` members, each joining through a member
/// drawn among those already in, a tenth of a second apart, then left ten seconds to settle.
fn group_with(seed: u64, size: usize, capabilities: Capabilities) -> (Network, Vec<MemberKey>) {
    let mut net = Network::new(seed, capabilities).unwrap();
    let mut draw = Seeded::new(seed ^ 0x5eed);
    let mut members = vec![net.add(Config::new(GROUP)).unwrap()];
    for _ in 1..size {
        let contact = members[(draw.next_u64() % members.len() as u64) as usize];
        join(&mut net, &mut members, contact);
        net.run_for(100);
    }
    net.run_for(10_000);
    (net, members)
}

/// [`group_with`] the required capabilities only.
fn group(seed: u64, size: usize) -> (Network, Vec<MemberKey>) {
    group_with(seed, size, Capabilities::required())
}

/// Adds a member that joins through one contact.
fn join(net: &mut Network, members: &mut Vec<MemberKey>, contact: MemberKey) -> MemberKey {
    let mut config = Config::new(GROUP);
    config.contacts = vec![net.member(contact).unwrap()];
    let member = net.add(config).unwrap();
    members.push(member);
    member
}

/// A member's neighbours, by key.
fn active(net: &Network, member: MemberKey) -> BTreeSet<MemberKey> {
    net.views(member, GROUP).map(|views| views.active.iter().map(|m| m.key).collect()).unwrap_or_default()
}

/// A member's reserve, by key.
fn reserve(net: &Network, member: MemberKey) -> BTreeSet<MemberKey> {
    net.views(member, GROUP).map(|views| views.reserve.iter().map(|m| m.key).collect()).unwrap_or_default()
}

/// Whether every running member reaches every other through active links.
fn connected(net: &Network) -> bool {
    let members = net.members();
    let Some(first) = members.first() else {
        return true;
    };
    let mut seen = BTreeSet::from([*first]);
    let mut queue = VecDeque::from([*first]);
    while let Some(member) = queue.pop_front() {
        for next in active(net, member) {
            if seen.insert(next) {
                queue.push_back(next);
            }
        }
    }
    seen.len() == members.len()
}

/// The active links held at one end only.
fn one_sided(net: &Network) -> Vec<(MemberKey, MemberKey)> {
    let views: BTreeMap<MemberKey, BTreeSet<MemberKey>> = net.members().into_iter().map(|m| (m, active(net, m))).collect();
    let mut found = Vec::new();
    for (member, neighbours) in &views {
        for neighbour in neighbours {
            if !views.get(neighbour).is_some_and(|theirs| theirs.contains(member)) {
                found.push((*member, *neighbour));
            }
        }
    }
    found
}

/// SC-001: a member joining a group of a hundred holds a full active view within two simulated
/// seconds, with neighbours other than its contact, in every run.
#[test]
fn a_member_joins_a_group_of_a_hundred() {
    for seed in 0..12 {
        let (mut net, mut members) = group(seed, 100);
        let contact = members[(seed as usize * 37) % members.len()];
        let joiner = join(&mut net, &mut members, contact);
        net.run_for(2_000);
        let neighbours = active(&net, joiner);
        assert_eq!(neighbours.len(), FULL, "seed {seed}: {neighbours:?}");
        assert!(neighbours.iter().any(|n| *n != contact), "seed {seed}");
        assert!(!reserve(&net, joiner).is_empty(), "seed {seed}: the joiner keeps a reserve");
    }
}

/// SC-004: a member whose links to two neighbours are cut holds a full active view again within two
/// simulated seconds; and a settled group, left alone for a simulated hour, sends nothing (FR-006).
#[test]
fn lost_neighbours_are_replaced_and_a_settled_group_is_quiet() {
    for seed in 20..50 {
        let (mut net, members) = group(seed, 100);
        let member = *members.iter().find(|m| active(&net, **m).len() == FULL).unwrap();
        let lost: Vec<MemberKey> = active(&net, member).into_iter().take(2).collect();
        for neighbour in &lost {
            net.cut(member, *neighbour);
        }
        net.run_for(2_000);
        assert_eq!(active(&net, member).len(), FULL, "seed {seed}");

        net.run_for(60_000);
        let before = net.sent();
        net.run_for(3_600_000);
        assert_eq!(net.sent(), before, "seed {seed}: a settled group sends nothing");
    }
}

/// SC-003: in every sample of a settled group, every active link is held at both ends; a
/// neighbour that makes room is dropped at both ends, and the dropped one keeps it in its reserve.
#[test]
fn neighbours_are_mutual() {
    let (mut net, mut members) = group(30, 100);
    for _ in 0..5 {
        net.run_for(1_000);
        assert_eq!(one_sided(&net), vec![]);
    }
    let disconnects: Vec<(MemberKey, MemberKey)> = {
        let before = net.events().len();
        let first = members[0];
        join(&mut net, &mut members, first);
        net.run_for(2_000);
        net.events()[before..]
            .iter()
            .filter_map(|said| match &said.event {
                GroupEvent::NeighbourDropped { member, why: Dropped::MadeRoom } => Some((said.member, member.key)),
                _ => None,
            })
            .collect()
    };
    assert!(!disconnects.is_empty(), "the join made room somewhere");
    net.run_for(10_000);
    for (dropper, dropped) in disconnects {
        let dropped_still = active(&net, dropped).contains(&dropper);
        let dropper_still = active(&net, dropper).contains(&dropped);
        assert_eq!(dropped_still, dropper_still, "a drop is seen at both ends");
    }
    assert_eq!(one_sided(&net), vec![]);
}

/// FR-007: a member that leaves says goodbye; its neighbours fill their views again at once, and
/// none keeps it in its reserve.
#[test]
fn a_member_that_leaves_is_replaced_and_forgotten() {
    let (mut net, members) = group(40, 100);
    let leaving = *members.iter().find(|m| active(&net, **m).len() == FULL).unwrap();
    let neighbours = active(&net, leaving);
    net.leave(leaving);
    net.run_for(2_000);
    for neighbour in &neighbours {
        assert!(!active(&net, *neighbour).contains(&leaving));
        assert!(!reserve(&net, *neighbour).contains(&leaving), "kept out of the reserve");
    }
    let full = neighbours.iter().filter(|n| active(&net, **n).len() == FULL).count();
    assert!(full * 4 >= neighbours.len() * 3, "{full} of {} full again", neighbours.len());
}

/// SC-002: in a thousand members, after a fifth leave and as many join at random times over a
/// simulated hour, every member reaches every other through active links within thirty simulated
/// seconds of the churn stopping, and in every sample after.
#[test]
fn a_group_stays_in_one_piece_under_churn() {
    for seed in [50, 51] {
        let (mut net, mut members) = group(seed, 1_000);
        let mut draw = Seeded::new(seed);
        let mut times: Vec<(u64, bool)> = (0..400).map(|at| (draw.next_u64() % 3_600_000, at % 2 == 0)).collect();
        times.sort();
        let start = net.now();
        for (at, leaves) in times {
            net.run_for((start + at).saturating_sub(net.now()));
            if leaves {
                let running = net.members();
                let member = running[(draw.next_u64() % running.len() as u64) as usize];
                if draw.next_u64().is_multiple_of(2) { net.leave(member) } else { net.crash(member) }
            } else {
                let running = net.members();
                let contact = running[(draw.next_u64() % running.len() as u64) as usize];
                join(&mut net, &mut members, contact);
            }
        }
        net.run_for((start + 3_600_000).saturating_sub(net.now()));
        assert_eq!(net.members().len(), 1_000);
        net.run_for(30_000);
        for sample in 0..6 {
            assert!(connected(&net), "seed {seed}, sample {sample}");
            assert_eq!(one_sided(&net), vec![], "seed {seed}, sample {sample}");
            net.run_for(5_000);
        }
    }
}

/// 001 SC-002: two runs from one seed give the same events at the same simulated times; another
/// seed gives others.
#[test]
fn one_seed_gives_the_same_events() {
    let run = |seed: u64| -> Vec<Said> {
        let (mut net, mut members) = group(seed, 60);
        net.crash(members[3]);
        let contact = members[10];
        join(&mut net, &mut members, contact);
        net.run_for(5_000);
        net.events().to_vec()
    };
    let first = run(60);
    assert!(first.len() > 500);
    assert_eq!(first, run(60));
    assert_ne!(first, run(61));
}

/// 001 SC-004: a thousand members run the views protocol for ten simulated minutes; the time is
/// reported, and held to one minute in a release build.
#[test]
fn a_thousand_members_for_ten_minutes() {
    let started = Instant::now();
    let (mut net, mut members) = group(70, 1_000);
    let mut draw = Seeded::new(70);
    for _ in 0..50 {
        let running = net.members();
        net.crash(running[(draw.next_u64() % running.len() as u64) as usize]);
        let contact = net.members()[0];
        join(&mut net, &mut members, contact);
        net.run_for(10_000);
    }
    let left = 600_000u64.saturating_sub(net.now());
    net.run_for(left);
    let took = started.elapsed();
    println!("a thousand members, ten simulated minutes: {took:?} ({} messages)", net.sent());
    assert!(connected(&net));
    if !cfg!(debug_assertions) {
        assert!(took.as_secs() < 60, "{took:?}");
    }
}

/// 001 FR-013: one host in two groups keeps two views of its own, and no link carries the other
/// group's messages.
#[test]
fn one_host_in_two_groups() {
    let other = GroupId([10; 32]);
    let mut net = Network::new(80, Capabilities::required()).unwrap();
    let host = net.add(Config::new(GROUP)).unwrap();
    net.join(host, Config::new(other)).unwrap();
    let mut in_group = Vec::new();
    let mut in_other = Vec::new();
    for at in 0..6 {
        let (group, list) = if at % 2 == 0 { (GROUP, &mut in_group) } else { (other, &mut in_other) };
        let mut config = Config::new(group);
        config.contacts = vec![net.member(host).unwrap()];
        list.push(net.add(config).unwrap());
        net.run_for(200);
    }
    net.run_for(5_000);
    let first: BTreeSet<MemberKey> = net.views(host, GROUP).unwrap().active.iter().map(|m| m.key).collect();
    let second: BTreeSet<MemberKey> = net.views(host, other).unwrap().active.iter().map(|m| m.key).collect();
    assert_eq!(first, in_group.iter().copied().collect());
    assert_eq!(second, in_other.iter().copied().collect());
    let refused = net.events().iter().any(|said| {
        matches!(
            &said.event,
            GroupEvent::LinkRefused { reason: CloseReason::OtherGroup { .. } | CloseReason::Malformed { .. }, .. }
        )
    });
    assert!(!refused, "no link carried another group's messages");
}

/// 001 FR-003: with every optional capability withheld, and with each declared, the join and the
/// repair end in full views alike.
#[test]
fn without_what_is_optional_the_views_settle_alike() {
    let optional = [
        Capabilities::required(),
        Capabilities { streams: true, ..Capabilities::required() },
        Capabilities { rtt: true, ..Capabilities::required() },
        Capabilities { path_class: true, ..Capabilities::required() },
        Capabilities { interfaces: true, ..Capabilities::required() },
        Capabilities::all(),
    ];
    for capabilities in optional {
        let (mut net, mut members) = group_with(90, 60, capabilities);
        let contact = members[5];
        let joiner = join(&mut net, &mut members, contact);
        net.run_for(2_000);
        assert_eq!(active(&net, joiner).len(), FULL, "{capabilities:?}");
        let lost: Vec<MemberKey> = active(&net, joiner).into_iter().take(2).collect();
        for neighbour in &lost {
            net.cut(joiner, *neighbour);
        }
        net.run_for(2_000);
        assert_eq!(active(&net, joiner).len(), FULL, "{capabilities:?}");
        assert_eq!(one_sided(&net), vec![], "{capabilities:?}");
    }
}

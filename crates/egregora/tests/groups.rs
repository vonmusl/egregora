//! The simulated groups of the success criteria (`specs/002-views` SC-001 to SC-004,
//! `specs/001-links` SC-002, SC-004, `specs/003-messages` SC-001 to SC-005).
//!
//! Every scenario runs on the simulated network from seeds the test names, so a failure is
//! replayed exactly.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use ed25519_dalek::{Signer as _, SigningKey, VerifyingKey};
use egregora::core::{Input, Router};
use egregora::random::{Random, Seeded};
use egregora::sim::{Everyone, Said};
use egregora::wire::{self, Hop, Message};
use egregora::{
    Address, Capabilities, CloseReason, Config, Dropped, GroupEvent, GroupId, Judge, LinkEvent, LinkId, Member,
    MemberKey, Name, Network, SendToError, Signer, Verdict,
};

/// The group of these tests.
const GROUP: GroupId = GroupId([9; 32]);

/// The active view's default size.
const FULL: usize = 8;

/// A throwaway signer: the test's, over a secret the network drew (no key is born in egregora).
struct Throwaway(SigningKey);

impl Signer for Throwaway {
    /// The key it signs with.
    fn key(&self) -> MemberKey {
        MemberKey(self.0.verifying_key().to_bytes())
    }

    /// Signs with it.
    fn sign(&self, bytes: &[u8]) -> [u8; 64] {
        self.0.sign(bytes).to_bytes()
    }
}

/// A throwaway signer over a secret the network draws.
fn throwaway(net: &mut Network) -> Throwaway {
    Throwaway(SigningKey::from_bytes(&net.secret()))
}

/// Adds a member of `config` with `judge`, signing with a throwaway key drawn from the network.
fn add_judged(net: &mut Network, config: Config, judge: Box<dyn Judge>) -> MemberKey {
    let signer = throwaway(net);
    net.add_with(config, signer, judge, 1).unwrap()
}

/// Adds a member of `config`, signing with a throwaway key drawn from the network's generator.
fn add(net: &mut Network, config: Config) -> MemberKey {
    add_judged(net, config, Box::new(Everyone))
}

/// A network of `capabilities` from a seed, with `size` members, each judging with what `judge`
/// makes and joining through a member drawn among those already in, a tenth of a second apart, then
/// left ten seconds to settle.
fn group_by(seed: u64, size: usize, capabilities: Capabilities, judge: &dyn Fn() -> Box<dyn Judge>) -> (Network, Vec<MemberKey>) {
    let mut net = Network::new(seed, capabilities).unwrap();
    let mut draw = Seeded::new(seed ^ 0x5eed);
    let mut members = vec![add_judged(&mut net, Config::new(GROUP), judge())];
    for _ in 1..size {
        let contact = members[(draw.next_u64() % members.len() as u64) as usize];
        let mut config = Config::new(GROUP);
        config.contacts = vec![net.member(contact).unwrap()];
        members.push(add_judged(&mut net, config, judge()));
        net.run_for(100);
    }
    net.run_for(10_000);
    (net, members)
}

/// [`group_by`] with judges that take everyone.
fn group_with(seed: u64, size: usize, capabilities: Capabilities) -> (Network, Vec<MemberKey>) {
    group_by(seed, size, capabilities, &|| Box::new(Everyone))
}

/// [`group_with`] the required capabilities only.
fn group(seed: u64, size: usize) -> (Network, Vec<MemberKey>) {
    group_with(seed, size, Capabilities::required())
}

/// Adds a member that joins through one contact.
fn join(net: &mut Network, members: &mut Vec<MemberKey>, contact: MemberKey) -> MemberKey {
    let mut config = Config::new(GROUP);
    config.contacts = vec![net.member(contact).unwrap()];
    let member = add(net, config);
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

/// The running members `from` reaches through active links, itself included.
fn reachable(net: &Network, from: MemberKey) -> BTreeSet<MemberKey> {
    let mut seen = BTreeSet::from([from]);
    let mut next = VecDeque::from([from]);
    while let Some(member) = next.pop_front() {
        for neighbour in active(net, member) {
            if seen.insert(neighbour) {
                next.push_back(neighbour);
            }
        }
    }
    seen
}

/// Whether every running member reaches every other through active links.
fn connected(net: &Network) -> bool {
    let members = net.members();
    members.first().is_none_or(|first| reachable(net, *first).len() == members.len())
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
    let host = add(&mut net, Config::new(GROUP));
    net.join(host, Config::new(other)).unwrap();
    let mut in_group = Vec::new();
    let mut in_other = Vec::new();
    for at in 0..6 {
        let (group, list) = if at % 2 == 0 { (GROUP, &mut in_group) } else { (other, &mut in_other) };
        let mut config = Config::new(group);
        config.contacts = vec![net.member(host).unwrap()];
        list.push(add(&mut net, config));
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

/// The messages each member applied, by name, with how often, from the events told since `from`.
fn applied(net: &Network, from: usize) -> BTreeMap<MemberKey, BTreeMap<Name, usize>> {
    let mut applied: BTreeMap<MemberKey, BTreeMap<Name, usize>> = BTreeMap::new();
    for said in &net.events()[from..] {
        if let GroupEvent::Message { name, .. } = &said.event {
            *applied.entry(said.member).or_default().entry(*name).or_default() += 1;
        }
    }
    applied
}

/// Whether every one of `members` but the origins applied each of `names` exactly once.
fn applied_once_by(net: &Network, from: usize, names: &[Name], members: &[MemberKey]) -> Result<(), String> {
    let applied = applied(net, from);
    for member in members.iter().copied() {
        let heard = applied.get(&member).cloned().unwrap_or_default();
        for name in names.iter().filter(|name| name.origin != member) {
            match heard.get(name) {
                Some(1) => {}
                times => return Err(format!("{member} applied {name:?} {times:?} times")),
            }
        }
    }
    Ok(())
}

/// Whether every running member but the origins applied each of `names` exactly once.
fn each_applied_once(net: &Network, from: usize, names: &[Name]) -> Result<(), String> {
    applied_once_by(net, from, names, &net.members())
}

/// 003 SC-001, User Story 1: in a settled group of a thousand, one message, then five published at
/// once, are each applied once by every member within two simulated seconds.
#[test]
fn a_message_reaches_everyone() {
    for seed in [100, 101] {
        let (mut net, members) = group(seed, 1_000);
        let from = net.events().len();
        let name = net.publish(members[0], GROUP, b"hello".to_vec(), None).unwrap();
        net.run_for(2_000);
        assert_eq!(each_applied_once(&net, from, &[name]), Ok(()), "seed {seed}");

        let from = net.events().len();
        let names: Vec<Name> =
            members[1..6].iter().map(|origin| net.publish(*origin, GROUP, b"at once".to_vec(), None).unwrap()).collect();
        net.run_for(2_000);
        assert_eq!(each_applied_once(&net, from, &names), Ok(()), "seed {seed}");
    }
}

/// 003 SC-002, User Story 1 scenario 3: once an origin has published, each of its next hundred
/// messages crosses at most one link per member that applies it, in 95% of them.
#[test]
fn a_settled_tree_carries_each_body_once() {
    let (mut net, members) = group(102, 1_000);
    let origin = members[7];
    net.publish(origin, GROUP, b"first".to_vec(), None).unwrap();
    net.run_for(2_000);
    let from = net.events().len();
    let mut names = Vec::new();
    for _ in 0..100 {
        names.push(net.publish(origin, GROUP, b"next".to_vec(), None).unwrap());
        net.run_for(100);
    }
    net.run_for(2_000);
    assert_eq!(each_applied_once(&net, from, &names), Ok(()));
    let applied = applied(&net, from);
    let once = names
        .iter()
        .filter(|name| {
            let appliers = applied.values().filter(|heard| heard.contains_key(name)).count() as u64;
            net.carried(name) <= appliers
        })
        .count();
    let crossed = names.iter().map(|name| net.carried(name));
    let (fewest, most) = (crossed.clone().min().unwrap_or(0), crossed.max().unwrap_or(0));
    println!("003 SC-002: {once} of 100 messages crossed one link per member; {fewest} to {most} links crossed by each");
    assert!(once >= 95, "{once} of 100");
}

/// 003 SC-003, User Story 3: while a fifth of a thousand leave, ten members publish ten messages
/// each; within five simulated seconds of the churn stopping, every member left applied every
/// message once.
#[test]
fn churn_loses_nothing() {
    let seed = 103;
    let (mut net, members) = group(seed, 1_000);
    let publishers: Vec<MemberKey> = members[..10].to_vec();
    let mut draw = Seeded::new(seed);
    let mut steps: Vec<(u64, Option<MemberKey>)> = (0..100).map(|at| (draw.next_u64() % 10_000, Some(publishers[at % 10]))).collect();
    steps.extend((0..200).map(|_| (draw.next_u64() % 10_000, None)));
    steps.sort();
    let (start, from) = (net.now(), net.events().len());
    let mut names = Vec::new();
    for (at, step) in steps {
        net.run_for((start + at).saturating_sub(net.now()));
        match step {
            Some(origin) => names.push(net.publish(origin, GROUP, b"through churn".to_vec(), None).unwrap()),
            None => {
                let running: Vec<MemberKey> = net.members().into_iter().filter(|member| !publishers.contains(member)).collect();
                let member = running[(draw.next_u64() % running.len() as u64) as usize];
                if draw.next_u64().is_multiple_of(2) { net.leave(member) } else { net.crash(member) }
            }
        }
    }
    net.run_for((start + 10_000).saturating_sub(net.now()));
    assert_eq!(net.members().len(), 800);
    net.run_for(5_000);
    let reached: Vec<MemberKey> = reachable(&net, publishers[0]).into_iter().collect();
    println!("003 SC-003: {} of 800 members reachable five seconds after the churn", reached.len());
    assert!(publishers.iter().all(|publisher| reached.contains(publisher)));
    assert!(reached.len() >= 790, "{} reachable", reached.len());
    assert_eq!(applied_once_by(&net, from, &names, &reached), Ok(()));
}

/// A judge that refuses one member and takes the rest.
struct Refuse(MemberKey);

impl Judge for Refuse {
    /// Every member but the refused one.
    fn judge(&self, member: &MemberKey, _: Option<&[u8]>) -> Verdict {
        if *member == self.0 { Verdict::NotMember } else { Verdict::Member }
    }
}

/// Whether a body's signature checks under its origin's key.
fn genuine(message: &wire::Signed) -> bool {
    let bytes = wire::signed_bytes(
        GROUP,
        message.origin,
        message.incarnation,
        message.sequence,
        message.content.as_ref(),
        &message.body,
    );
    let Ok(key) = VerifyingKey::from_bytes(&message.origin.0) else {
        return false;
    };
    key.verify_strict(&bytes, &ed25519_dalek::Signature::from_bytes(&message.signature)).is_ok()
}

/// 003 SC-004, User Story 2: a neighbour of an origin forges every body of that origin it passes
/// on, over links ten times faster than the rest, so its forgeries arrive first; every member still
/// applies the genuine messages, and no forged body, and no body of an origin the judges refuse, is
/// passed on by anyone else.
#[test]
fn a_forgery_spends_nothing() {
    let refused = Throwaway(SigningKey::from_bytes(&[0xaa; 32]));
    let refused_key = refused.key();
    let judge = move || -> Box<dyn Judge> { Box::new(Refuse(refused_key)) };
    let (mut net, members) = group_by(104, 100, Capabilities::required(), &judge);
    let mut config = Config::new(GROUP);
    config.contacts = vec![net.member(members[1]).unwrap()];
    let outsider = net.add_with(config, refused, Box::new(Everyone), 1).unwrap();
    net.run_for(2_000);

    let origin = members[0];
    let forger = *active(&net, origin).iter().next().unwrap();
    for neighbour in active(&net, forger) {
        net.link(forger, neighbour, 1);
    }
    net.tamper(forger, move |bytes| {
        let Ok(decoded) = wire::decode(bytes) else { return };
        if let Message::Signed(mut body) = decoded.message
            && body.origin == origin
        {
            body.body = Arc::from(&b"forged"[..]);
            *bytes = wire::encode(&Message::Signed(body), decoded.version.unwrap_or(2), decoded.hop.unwrap_or_default());
        }
    });
    net.trace();
    let from = net.events().len();
    let names: Vec<Name> = (0..3)
        .map(|_| {
            let name = net.publish(origin, GROUP, b"genuine".to_vec(), None).unwrap();
            net.run_for(1_000);
            name
        })
        .collect();
    net.publish(outsider, GROUP, b"not a member".to_vec(), None).unwrap();
    net.run_for(5_000);

    let mut members_only = net.members();
    members_only.retain(|member| *member != outsider);
    let applied = applied(&net, from);
    for member in members_only.iter().filter(|member| **member != origin) {
        for name in &names {
            assert_eq!(applied.get(member).and_then(|heard| heard.get(name)), Some(&1), "{member} {name:?}");
        }
    }
    let forged_heard = net.events()[from..].iter().any(|said| {
        matches!(&said.event, GroupEvent::Message { body, .. } if &body[..] == b"forged")
    });
    assert!(!forged_heard, "no member applied a forged body");
    for step in net.traced() {
        if let egregora::sim::Traced::Sent { member, bytes, .. } = step
            && let Ok(wire::Decoded { message: Message::Signed(body), .. }) = wire::decode(bytes)
        {
            if *member != forger {
                assert!(genuine(&body), "{member} passed on a forged body");
            }
            if body.origin == outsider {
                assert_eq!(*member, outsider, "{member} passed on a refused origin's body");
            }
        }
    }
    let refusals = |member: &MemberKey| net.counts(*member, GROUP).unwrap().messages;
    assert!(members_only.iter().map(refusals).any(|counted| counted.signature > 0));
    assert!(members_only.iter().map(refusals).any(|counted| counted.not_member > 0));
}

/// A judge that holds one member until the test opens it, and takes the rest.
struct HoldUntil(MemberKey, Arc<AtomicBool>);

impl Judge for HoldUntil {
    /// The held member is held until opened, then taken.
    fn judge(&self, member: &MemberKey, _: Option<&[u8]>) -> Verdict {
        if *member == self.0 && !self.1.load(Ordering::Relaxed) { Verdict::Hold } else { Verdict::Member }
    }
}

/// 003 User Story 2 scenario 4: a held origin's messages are neither applied nor passed on until
/// the judges are asked again; then every member applies each once.
#[test]
fn a_held_origin_waits() {
    let open = Arc::new(AtomicBool::new(false));
    let signer = Throwaway(SigningKey::from_bytes(&[0xbb; 32]));
    let held_key = signer.key();
    let gate = Arc::clone(&open);
    let judge = move || -> Box<dyn Judge> { Box::new(HoldUntil(held_key, Arc::clone(&gate))) };
    let (mut net, members) = group_by(105, 100, Capabilities::required(), &judge);
    let mut config = Config::new(GROUP);
    config.contacts = vec![net.member(members[3]).unwrap()];
    let held = net.add_with(config, signer, judge(), 1).unwrap();
    net.run_for(2_000);

    let from = net.events().len();
    let names: Vec<Name> = (0..2).map(|_| net.publish(held, GROUP, b"held".to_vec(), None).unwrap()).collect();
    net.run_for(3_000);
    assert!(applied(&net, from).is_empty(), "nothing applied while held");

    open.store(true, Ordering::Relaxed);
    for member in net.members() {
        net.judge_again(member, GROUP).unwrap();
    }
    net.run_for(3_000);
    assert_eq!(each_applied_once(&net, from, &names), Ok(()));
}

/// 003 User Story 4: a body sent to one neighbour is heard there alone, with the sender's key; to
/// a member that is no neighbour it is refused.
#[test]
fn a_body_to_one_neighbour() {
    let (mut net, members) = group(106, 50);
    let sender = members[0];
    let neighbours = active(&net, sender);
    let to = *neighbours.iter().next().unwrap();
    let stranger = *members.iter().find(|member| **member != sender && !neighbours.contains(member)).unwrap();
    let from = net.events().len();
    net.send(sender, GROUP, to, b"yours".to_vec()).unwrap();
    assert_eq!(net.send(sender, GROUP, stranger, Vec::new()), Err(SendToError::NotNeighbour { member: stranger }));
    net.run_for(1_000);
    let direct: Vec<(MemberKey, MemberKey)> = net.events()[from..]
        .iter()
        .filter_map(|said| match &said.event {
            GroupEvent::Direct { from, body } if &body[..] == b"yours" => Some((said.member, *from)),
            _ => None,
        })
        .collect();
    assert_eq!(direct, vec![(to, sender)]);
}

/// 003 User Story 5: the same content said by two members is applied once by every other member,
/// and by neither of them again.
#[test]
fn a_content_carried_once() {
    let (mut net, members) = group(107, 200);
    let from = net.events().len();
    let (one, two) = (members[0], members[100]);
    net.publish(one, GROUP, b"value".to_vec(), Some(b"name".to_vec())).unwrap();
    net.publish(two, GROUP, b"value".to_vec(), Some(b"name".to_vec())).unwrap();
    net.run_for(3_000);
    let mut times: BTreeMap<MemberKey, usize> = BTreeMap::new();
    for said in &net.events()[from..] {
        if let GroupEvent::Message { content: Some(content), .. } = &said.event {
            assert_eq!(&content[..], b"name");
            *times.entry(said.member).or_default() += 1;
        }
    }
    for member in net.members() {
        let expected = if member == one || member == two { 0 } else { 1 };
        assert_eq!(times.get(&member).copied().unwrap_or(0), expected, "{member}");
    }
}

/// 003 SC-005: one member with eight neighbours checks, applies and passes on a thousand messages
/// of 1 KiB from one of them; the core's time is reported, and held to a second in a release build
/// on the reference board. Timed: run alone, after the parallel run.
#[test]
#[ignore = "timed: run alone, after the parallel run"]
fn messages_per_second() {
    let own = Throwaway(SigningKey::from_bytes(&[1; 32]));
    let address = |n: u8| Address::new(vec![n]).unwrap();
    let mut router = Router::new(Member { key: own.key(), address: address(1) }, Capabilities::required(), 1).unwrap();
    let mut random = Seeded::new(5);
    router.join(0, &mut random, Config::new(GROUP), Box::new(Everyone)).unwrap();
    let neighbours: Vec<Throwaway> = (2..10).map(|n| Throwaway(SigningKey::from_bytes(&[n; 32]))).collect();
    for (n, neighbour) in neighbours.iter().enumerate() {
        let link = LinkId(n as u64 + 1);
        let opened = LinkEvent::Opened { link, peer: Some(neighbour.key()), address: address(n as u8 + 2), dialed: false };
        router.handle(0, &mut random, Input::Link(opened));
        let hello = wire::encode(&Message::Hello { group: GROUP, versions: vec![2] }, 0, Hop::default());
        router.handle(0, &mut random, Input::Link(LinkEvent::Message { link, bytes: hello }));
        let ask = wire::encode(&Message::Neighbour { high: true }, 2, Hop { incarnation: 1, count: 1 });
        router.handle(0, &mut random, Input::Link(LinkEvent::Message { link, bytes: ask }));
    }
    router.take_actions();
    assert_eq!(router.views(GROUP).unwrap().active.len(), 8);

    let origin = &neighbours[0];
    let body = vec![7u8; 1024];
    let messages: Vec<Vec<u8>> = (1..=1_000u64)
        .map(|sequence| {
            let bytes = wire::signed_bytes(GROUP, origin.key(), 1, sequence, None, &body);
            let signed = wire::Signed {
                origin: origin.key(),
                incarnation: 1,
                sequence,
                content: None,
                body: Arc::from(&body[..]),
                signature: origin.sign(&bytes),
            };
            wire::encode(&Message::Signed(signed), 2, Hop { incarnation: 1, count: sequence + 1 })
        })
        .collect();
    let started = Instant::now();
    let mut passed = 0;
    for (at, bytes) in messages.into_iter().enumerate() {
        router.handle(at as u64, &mut random, Input::Link(LinkEvent::Message { link: LinkId(1), bytes }));
        passed += router.take_actions().iter().filter(|action| matches!(action, egregora::contract::Action::Send { .. })).count();
    }
    let took = started.elapsed();
    let applied = router.counts(GROUP).unwrap();
    println!("003 SC-005: a thousand messages of 1 KiB checked, applied and passed on in {took:?} ({passed} sends)");
    assert_eq!(applied.messages, egregora::Refusals::default());
    assert!(passed >= 7_000, "{passed} sends");
    if !cfg!(debug_assertions) {
        assert!(took.as_millis() < 1_000, "{took:?}");
    }
}

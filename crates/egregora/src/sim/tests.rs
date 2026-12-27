//! The simulated network keeps the contract (`specs/001-links` FR-011, FR-002; tasks T009, T017).

use super::*;

/// The group of these tests.
const GROUP: GroupId = GroupId([7; 32]);

/// A network of every capability from a seed.
fn network(seed: u64) -> Network {
    Network::new(seed, Capabilities::all()).unwrap()
}

/// Adds a member with the given contacts, signing with a throwaway key drawn from the network.
fn add(net: &mut Network, contacts: &[MemberKey]) -> MemberKey {
    let mut config = Config::new(GROUP);
    config.contacts = contacts.iter().map(|key| net.member(*key).unwrap()).collect();
    let signer = crate::testing::Throwaway::from_secret(net.secret());
    net.add(config, signer).unwrap()
}

/// The links that opened at a member, with their peer and whether it dialed.
fn openings(net: &Network, member: MemberKey) -> Vec<(LinkId, Option<MemberKey>, bool)> {
    net.traced()
        .iter()
        .filter_map(|step| match step {
            Traced::Input { member: at, input: Input::Link(LinkEvent::Opened { link, peer, dialed, .. }), .. }
                if *at == member =>
            {
                Some((*link, *peer, *dialed))
            }
            _ => None,
        })
        .collect()
}

/// A link opens on both ends, each naming the other's key.
#[test]
fn a_link_names_each_peer() {
    let mut net = network(1);
    net.trace();
    let a = add(&mut net, &[]);
    let b = add(&mut net, &[a]);
    net.run_for(1_000);
    let at_b = openings(&net, b);
    let at_a = openings(&net, a);
    assert_eq!(at_b.len(), 1);
    assert_eq!(at_b[0].1, Some(a));
    assert!(at_b[0].2, "b dialed");
    assert_eq!(at_a, vec![(at_b[0].0, Some(b), false)]);
    assert_eq!(net.views(a, GROUP).unwrap().active, vec![net.member(b).unwrap()]);
    assert_eq!(net.views(b, GROUP).unwrap().active, vec![net.member(a).unwrap()]);
}

/// Every message arrives whole, in order, after the delay the test set.
#[test]
fn messages_arrive_whole_in_order_after_the_delay() {
    let mut net = network(2);
    net.trace();
    let a = add(&mut net, &[]);
    let b = add(&mut net, &[]);
    net.link(a, b, 37);
    net.contacts(b, GROUP, vec![net.member(a).unwrap()]).unwrap();
    net.run_for(1_000);
    let sent: Vec<(u64, LinkId, Vec<u8>)> = net
        .traced()
        .iter()
        .filter_map(|step| match step {
            Traced::Sent { at, member, link, bytes } if *member == b => Some((*at, *link, bytes.clone())),
            _ => None,
        })
        .collect();
    let received: Vec<(u64, LinkId, Vec<u8>)> = net
        .traced()
        .iter()
        .filter_map(|step| match step {
            Traced::Input { at, member, input: Input::Link(LinkEvent::Message { link, bytes }) } if *member == a => {
                Some((*at, *link, bytes.clone()))
            }
            _ => None,
        })
        .collect();
    assert!(sent.len() >= 2, "a hello and a join at least: {sent:?}");
    let shifted: Vec<(u64, LinkId, Vec<u8>)> = sent.into_iter().map(|(at, link, bytes)| (at + 37, link, bytes)).collect();
    assert_eq!(received, shifted);
}

/// A cut closes the link on both ends at once, with its reason.
#[test]
fn a_cut_closes_both_ends() {
    let mut net = network(3);
    let a = add(&mut net, &[]);
    let b = add(&mut net, &[a]);
    net.run_for(1_000);
    net.trace();
    net.cut(a, b);
    net.run_for(1);
    let closed: Vec<(u64, MemberKey, CloseReason)> = net
        .traced()
        .iter()
        .filter_map(|step| match step {
            Traced::Input { at, member, input: Input::Link(LinkEvent::Closed { reason, .. }) } => {
                Some((*at, *member, reason.clone()))
            }
            _ => None,
        })
        .collect();
    let cut = CloseReason::Network("cut".to_string());
    assert_eq!(closed.len(), 2);
    assert!(closed.iter().all(|(at, _, reason)| *at == 1_000 && *reason == cut));
    assert!(closed.iter().any(|(_, member, _)| *member == a) && closed.iter().any(|(_, member, _)| *member == b));
}

/// A partition closes every link across it and fails dials across it, until it heals.
#[test]
fn a_partition_holds_until_healed() {
    let mut net = network(4);
    let a = add(&mut net, &[]);
    let b = add(&mut net, &[a]);
    net.run_for(1_000);
    net.trace();
    net.partition(&[&[a], &[b]]);
    net.run_for(3_000);
    assert!(net.views(a, GROUP).unwrap().active.is_empty());
    assert!(net.views(b, GROUP).unwrap().active.is_empty());
    let failed = net
        .traced()
        .iter()
        .any(|step| matches!(step, Traced::Input { input: Input::Link(LinkEvent::DialFailed { .. }), .. }));
    assert!(failed, "a dial across the partition fails");
    net.heal();
    net.run_for(10_000);
    assert_eq!(net.views(a, GROUP).unwrap().active, vec![net.member(b).unwrap()]);
    assert_eq!(net.views(b, GROUP).unwrap().active, vec![net.member(a).unwrap()]);
}

/// One seed gives the same run, step by step; another gives another.
#[test]
fn one_seed_gives_one_run() {
    let run = |seed: u64| {
        let mut net = network(seed);
        net.trace();
        let first = add(&mut net, &[]);
        for _ in 0..12 {
            add(&mut net, &[first]);
        }
        net.run_for(5_000);
        net.traced().to_vec()
    };
    assert_eq!(run(9), run(9));
    assert_ne!(run(9), run(10));
}

/// A network that withholds a required capability is refused, naming it (001 FR-002).
#[test]
fn a_network_without_a_required_capability_is_refused() {
    let names = ["proven_peer", "confidential", "reliable_ordered", "link_events", "dial"];
    for (at, name) in names.iter().enumerate() {
        let mut capabilities = Capabilities::all();
        let flags = [
            &mut capabilities.proven_peer,
            &mut capabilities.confidential,
            &mut capabilities.reliable_ordered,
            &mut capabilities.link_events,
            &mut capabilities.dial,
        ];
        *flags.into_iter().nth(at).unwrap() = false;
        let error = Network::new(1, capabilities).err().unwrap();
        assert_eq!(error, StartError::Missing { missing: vec![*name] });
    }
}

//! The driver runs the core over a real adapter (`specs/001-links` FR-002, FR-004, FR-013;
//! `specs/002-views` FR-007, FR-009; tasks T017, T020, T052).
//!
//! The adapter here is a pipe in memory between hosts of one test: it names each peer by its key,
//! delivers whole messages in order, and reports each link's opening and closing.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::mpsc;

use super::*;
use crate::contract::{Address, Capabilities, LinkId, MemberKey, SendError};
use crate::core::Dropped;
use crate::random::Seeded;
use crate::sim::Everyone;
use crate::testing::Throwaway;

/// The group of these tests.
const GROUP: GroupId = GroupId([3; 32]);

/// The hosts of one test, by address, and the links between them.
#[derive(Default)]
struct Wire {
    hosts: Mutex<BTreeMap<Address, (MemberKey, mpsc::UnboundedSender<LinkEvent>)>>,
    links: Mutex<BTreeMap<LinkId, [Address; 2]>>,
    next: AtomicU64,
}

/// One host's end of the wire.
struct Pipe {
    own: Member,
    wire: Arc<Wire>,
    capabilities: Capabilities,
}

impl Pipe {
    /// The other end of a link, and how to reach it.
    fn other(&self, link: LinkId) -> Option<mpsc::UnboundedSender<LinkEvent>> {
        let ends = self.wire.links.lock().unwrap().get(&link)?.clone();
        let other = if ends[0] == self.own.address { &ends[1] } else { &ends[0] };
        self.wire.hosts.lock().unwrap().get(other).map(|(_, sender)| sender.clone())
    }

    /// This host's own queue of events.
    fn own_queue(&self) -> mpsc::UnboundedSender<LinkEvent> {
        self.wire.hosts.lock().unwrap()[&self.own.address].1.clone()
    }
}

impl Adapter for Pipe {
    /// What the test declared.
    fn capabilities(&self) -> Capabilities {
        self.capabilities
    }

    /// This host.
    fn local(&self) -> Member {
        self.own.clone()
    }

    /// Opens a link to the host at the address, on both ends, or fails the dial.
    fn dial(&self, address: &Address) {
        let own = self.own_queue();
        let target = self.wire.hosts.lock().unwrap().get(address).cloned();
        let Some((key, sender)) = target else {
            let _ = own.send(LinkEvent::DialFailed { address: address.clone(), cause: "nobody there".into() });
            return;
        };
        let link = LinkId(self.wire.next.fetch_add(1, Ordering::Relaxed) + 1);
        self.wire.links.lock().unwrap().insert(link, [self.own.address.clone(), address.clone()]);
        let _ = sender.send(LinkEvent::Opened { link, peer: Some(self.own.key), address: self.own.address.clone(), dialed: false });
        let _ = own.send(LinkEvent::Opened { link, peer: Some(key), address: address.clone(), dialed: true });
    }

    /// Hands a message to the other end.
    fn send(&self, link: LinkId, bytes: Vec<u8>) -> Result<(), SendError> {
        let other = self.other(link).ok_or_else(|| SendError { link, cause: "no such link".into(), full: None })?;
        other.send(LinkEvent::Message { link, bytes }).map_err(|_| SendError { link, cause: "the peer stopped".into(), full: None })
    }

    /// Closes the link at the other end, with the reason.
    fn close(&self, link: LinkId, reason: &CloseReason) {
        if let Some(other) = self.other(link) {
            let _ = other.send(LinkEvent::Closed { link, reason: reason.clone() });
        }
        self.wire.links.lock().unwrap().remove(&link);
    }
}

/// Host `n`: the key of throwaway signer `n`, reached at the byte `n`.
fn member(n: u8) -> Member {
    Member { key: Throwaway::new(n).key(), address: Address::new(vec![n]).unwrap() }
}

/// Starts host `n` on the wire: its queue is forwarded, in order, to the driver's bounded channel.
fn host(wire: &Arc<Wire>, n: u8) -> (Host, Member) {
    let own = member(n);
    let (queue, mut forward) = mpsc::unbounded_channel();
    wire.hosts.lock().unwrap().insert(own.address.clone(), (own.key, queue));
    let (events, receiver) = events();
    tokio::spawn(async move {
        while let Some(event) = forward.recv().await {
            if events.report(event).await.is_err() {
                return;
            }
        }
    });
    let pipe = Pipe { own: own.clone(), wire: wire.clone(), capabilities: Capabilities::required() };
    (Host::start(pipe, receiver, Seeded::new(u64::from(n)), Throwaway::new(n), 1).unwrap(), own)
}

/// The next event of a subscription, within a second.
async fn next(subscription: &mut Subscription) -> GroupEvent {
    tokio::time::timeout(Duration::from_secs(1), subscription.next()).await.unwrap().unwrap()
}

/// Waits until a subscription shows `key` among the neighbours, in its views or as taken.
async fn until_neighbour(subscription: &mut Subscription, key: MemberKey) {
    loop {
        match next(subscription).await {
            GroupEvent::Views(views) if views.active.iter().any(|member| member.key == key) => return,
            GroupEvent::NeighbourTaken(member) if member.key == key => return,
            _ => {}
        }
    }
}

/// The next event that is not a reserve's change.
async fn next_neighbour_event(subscription: &mut Subscription) -> GroupEvent {
    loop {
        let event = next(subscription).await;
        if !matches!(event, GroupEvent::ReserveTaken(_) | GroupEvent::ReserveDropped { .. }) {
            return event;
        }
    }
}

/// Two hosts join one group over the pipe; a subscription gives both views whole first, then each
/// change as it happens; a host that leaves is dropped with its goodbye.
#[tokio::test]
async fn two_hosts_link_and_part() {
    let wire = Arc::new(Wire::default());
    let (first, one) = host(&wire, 1);
    let (second, two) = host(&wire, 2);
    let group = first.join(Config::new(GROUP), Box::new(Everyone)).await.unwrap();
    let mut watch = group.subscribe().await.unwrap();
    assert_eq!(next(&mut watch).await, GroupEvent::Views(crate::core::Views::default()));

    let mut config = Config::new(GROUP);
    config.contacts = vec![one.clone()];
    let joined = second.join(config, Box::new(Everyone)).await.unwrap();
    assert_eq!(next_neighbour_event(&mut watch).await, GroupEvent::NeighbourTaken(two.clone()));
    let mut other = joined.subscribe().await.unwrap();
    let GroupEvent::Views(views) = next(&mut other).await else { panic!("the views come first") };
    assert_eq!(views.active, vec![one]);

    joined.leave().await.unwrap();
    let dropped = GroupEvent::NeighbourDropped { member: two, why: Dropped::Goodbye };
    assert_eq!(next_neighbour_event(&mut watch).await, dropped);
    assert_eq!(group.counts().await.unwrap(), Counts::default());
}

/// A host over an adapter that lacks a required capability is refused, naming it; a group's
/// configuration out of range, or joined twice, is refused.
#[tokio::test]
async fn what_breaks_the_contract_or_the_ranges_is_refused() {
    let wire = Arc::new(Wire::default());
    let capabilities = Capabilities { reliable_ordered: false, ..Capabilities::required() };
    let pipe = Pipe { own: member(9), wire: wire.clone(), capabilities };
    let (_, receiver) = events();
    let refused = Host::start(pipe, receiver, Seeded::new(9), Throwaway::new(9), 1).err().unwrap();
    assert_eq!(refused, StartError::Missing { missing: vec!["reliable_ordered"] });

    let (host, _) = host(&wire, 4);
    let mut config = Config::new(GROUP);
    config.active = 1;
    let error = host.join(config, Box::new(Everyone)).await.err().unwrap();
    assert_eq!(error, JoinError::Config(crate::core::ConfigError { option: "active", value: 1, range: "2 to 16" }));
    let _group = host.join(Config::new(GROUP), Box::new(Everyone)).await.unwrap();
    assert_eq!(host.join(Config::new(GROUP), Box::new(Everyone)).await.err().unwrap(), JoinError::AlreadyJoined { group: GROUP });
}

/// An adapter that stops ends the host: every call after says so.
#[tokio::test]
async fn an_adapter_that_stops_stops_the_host() {
    let pipe = Pipe { own: member(5), wire: Arc::new(Wire::default()), capabilities: Capabilities::required() };
    let (events, receiver) = events();
    let host = Host::start(pipe, receiver, Seeded::new(5), Throwaway::new(5), 1).unwrap();
    let group = host.join(Config::new(GROUP), Box::new(Everyone)).await.unwrap();
    drop(events);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(group.subscribe().await.err().unwrap(), SubscribeError::Stopped(Stopped));
    assert_eq!(host.join(Config::new(GroupId([4; 32])), Box::new(Everyone)).await.err().unwrap(), JoinError::Stopped);
}

/// Outside a tokio runtime, the host is refused rather than left without a task.
#[test]
fn a_host_needs_a_runtime() {
    let pipe = Pipe { own: member(6), wire: Arc::new(Wire::default()), capabilities: Capabilities::required() };
    let (_, receiver) = events();
    assert_eq!(Host::start(pipe, receiver, Seeded::new(6), Throwaway::new(6), 1).err().unwrap(), StartError::NoRuntime);
}

/// A host is refused an incarnation of 0, a signer that names another key than the adapter's
/// member, and one that does not sign with the key it names, naming why (001 FR-015, 003 FR-002).
#[tokio::test]
async fn a_wrong_signer_or_incarnation_is_refused() {
    let start = |signer: Throwaway, incarnation| {
        let pipe = Pipe { own: member(7), wire: Arc::new(Wire::default()), capabilities: Capabilities::required() };
        let (_, receiver) = events();
        Host::start(pipe, receiver, Seeded::new(7), signer, incarnation).err()
    };
    assert_eq!(start(Throwaway::new(7), 0), Some(StartError::Incarnation));
    let other = StartError::Signer { cause: "names another key than the member's".into() };
    assert_eq!(start(Throwaway::new(8), 1), Some(other));
    let liar = StartError::Signer { cause: "signs with another key than the one it names".into() };
    assert_eq!(start(Throwaway::lying(7, 8), 1), Some(liar));
    assert!(start(Throwaway::new(7), 1).is_none());
}

/// A body one host publishes reaches the other host's subscription, with its origin, name and
/// body; a body sent to the neighbour alone reaches it as direct (003 FR-001, FR-014, FR-015).
#[tokio::test]
async fn a_published_body_reaches_the_other_host() {
    let wire = Arc::new(Wire::default());
    let (first, one) = host(&wire, 11);
    let (second, two) = host(&wire, 12);
    let group = first.join(Config::new(GROUP), Box::new(Everyone)).await.unwrap();
    let mut mine = group.subscribe().await.unwrap();
    let mut config = Config::new(GROUP);
    config.contacts = vec![one.clone()];
    let joined = second.join(config, Box::new(Everyone)).await.unwrap();
    let mut watch = joined.subscribe().await.unwrap();
    until_neighbour(&mut mine, two.key).await;
    until_neighbour(&mut watch, one.key).await;

    let name = group.publish(b"hello".to_vec(), None).await.unwrap();
    assert_eq!(name, crate::messages::Name { origin: one.key, incarnation: 1, sequence: 1 });
    let heard = loop {
        if let GroupEvent::Message { origin, name, body, .. } = next(&mut watch).await {
            break (origin, name, body);
        }
    };
    assert_eq!(heard, (one.key, name, Arc::from(&b"hello"[..])));

    group.send(two.key, b"to you".to_vec()).await.unwrap();
    let direct = loop {
        if let GroupEvent::Direct { from, body } = next(&mut watch).await {
            break (from, body);
        }
    };
    assert_eq!(direct, (one.key, Arc::from(&b"to you"[..])));
}

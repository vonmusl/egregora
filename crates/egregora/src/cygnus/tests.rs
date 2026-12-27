//! cygnus's adapter over two endpoints on loopback (`specs/001-links` User Story 1, FR-012, SC-001;
//! tasks T010 to T016). Each endpoint has a throwaway key from a seed and no chain, admits the one key
//! its test expects by a policy of the test's, and runs on `cygnus-aws-lc`'s profile; no relay, no
//! route out.

use std::time::Instant;

use cygnus_aws_lc::AwsLc;
use cygnus_core::admission::{Admission, Candidate, GroupName, Hold, OnVerdict, Refused};
use cygnus_core::chain::Chain;
use cygnus_core::config::Options;
use cygnus_core::identity::IdentityKey;
use cygnus_core::order::Timeless;
use cygnus_core::tls::Credentials;
use cygnus_core::transport::Ended;

use super::*;
use crate::contract::GroupId;
use crate::core::{Config, GroupEvent};
use crate::random::Seeded;
use crate::runtime::{EventsReceiver, Host, Subscription, events};
use crate::sim::Everyone;
use crate::testing::Throwaway;

/// The group of these tests.
const GROUP: GroupId = GroupId([5; 32]);

/// The longest any one step of these tests waits.
const STEP: Duration = Duration::from_secs(10);

/// Admits the one key it expects, and refuses every other.
struct Only(PublicKey);

impl Admission for Only {
    /// The expected key, in no group; any other, refused.
    fn admit(&self, candidate: &Candidate, _on: OnVerdict) -> Result<(Option<GroupName>, Hold), Refused> {
        if candidate.key() == self.0 { Ok((None, Hold::none())) } else { Err(Refused::new(1, "not the key this test expects")) }
    }
}

/// The throwaway identity of `seed`.
fn identity(seed: u8) -> IdentityKey {
    IdentityKey::from_seed([seed; 32])
}

/// The member key of the identity of `seed`.
fn member(seed: u8) -> MemberKey {
    MemberKey(identity(seed).public_key().to_bytes())
}

/// The endpoint of the identity of `seed`, on loopback, with no chain, admitting the identity of
/// `admits` alone; in the network whose root is the identity of `network`, or its own; serving the
/// members' protocol when `members` (T010).
async fn endpoint(seed: u8, admits: u8, network: Option<u8>, members: bool) -> Arc<Endpoint> {
    let options = Options {
        listen: "127.0.0.1:0".parse().expect("an address"),
        members,
        network: network.map(|root| identity(root).public_key()),
        ..Options::default()
    };
    let credentials = Credentials::new(Chain::empty(), identity(seed)).expect("credentials");
    let policy = Arc::new(Only(identity(admits).public_key()));
    let bound = Endpoint::bind(options, credentials, policy, AwsLc::recommended(), Box::new(Timeless::new(0))).await;
    Arc::new(bound.unwrap_or_else(|error| panic!("binding endpoint {seed}: {error}")))
}

/// The adapter over `endpoint` on the members' protocol, and the channel it reports on.
fn adapter(endpoint: &Arc<Endpoint>) -> (Cygnus, EventsReceiver) {
    let (sender, receiver) = events();
    (Cygnus::new(Arc::clone(endpoint), Protocol::Members, sender).expect("an adapter"), receiver)
}

/// Where `endpoint` is reached: its key, and the addresses it is bound to.
fn reach(endpoint: &Endpoint) -> Address {
    address(MemberKey(endpoint.public_key().to_bytes()), &endpoint.local())
}

/// The next event of `receiver` that is not a measure, within a step.
async fn next(receiver: &mut EventsReceiver) -> LinkEvent {
    loop {
        let event = tokio::time::timeout(STEP, receiver.next()).await.expect("an event in time").expect("the adapter reporting");
        if !matches!(event, LinkEvent::Rtt { .. } | LinkEvent::Path { .. }) {
            return event;
        }
    }
}

/// The link the next event of `receiver` opens, checking its peer and its side.
async fn opened(receiver: &mut EventsReceiver, peer: MemberKey, dialed: bool) -> LinkId {
    match next(receiver).await {
        LinkEvent::Opened { link, peer: named, dialed: side, .. } => {
            assert_eq!((named, side), (Some(peer), dialed), "the link names the key cygnus proved, on its side");
            link
        }
        other => panic!("a link opened, not {other:?}"),
    }
}

/// The bytes of the next message of `receiver`, on `link`.
async fn message(receiver: &mut EventsReceiver, link: LinkId) -> Vec<u8> {
    match next(receiver).await {
        LinkEvent::Message { link: on, bytes } if on == link => bytes,
        other => panic!("a message on {link}, not {other:?}"),
    }
}

/// Waits until `watch` shows the member of `key` among the neighbours.
async fn neighbour(watch: &mut Subscription, key: MemberKey) {
    loop {
        match tokio::time::timeout(STEP, watch.next()).await.expect("a views event in time").expect("the host running") {
            GroupEvent::Views(views) if views.active.iter().any(|member| member.key == key) => return,
            GroupEvent::NeighbourTaken(member) if member.key == key => return,
            _ => {}
        }
    }
}

/// Two hosts over cygnus: one given the other as its contact; the link opens, each end naming the
/// other's proven key, the hellos agree and each becomes the other's neighbour — in under 200 ms from
/// the dial (User Story 1, SC-001). Timed: run alone, after the parallel run.
#[tokio::test]
#[ignore = "timed: run alone, after the parallel run"]
async fn two_members_link_over_cygnus() {
    let (first, second) = (endpoint(1, 2, None, true).await, endpoint(2, 1, None, true).await);
    let (one, ones) = adapter(&first);
    let (two, twos) = adapter(&second);
    let first_host = Host::start(one, ones, Seeded::new(1), Throwaway::new(1), 1).expect("a host");
    let second_host = Host::start(two, twos, Seeded::new(2), Throwaway::new(2), 1).expect("a host");
    let first_group = first_host.join(Config::new(GROUP), Box::new(Everyone)).await.expect("joined");
    let mut first_watch = first_group.subscribe().await.expect("a subscription");

    let mut config = Config::new(GROUP);
    config.contacts = vec![Member { key: member(1), address: reach(&first) }];
    let started = Instant::now();
    let second_group = second_host.join(config, Box::new(Everyone)).await.expect("joined");
    let mut second_watch = second_group.subscribe().await.expect("a subscription");
    neighbour(&mut second_watch, member(1)).await;
    neighbour(&mut first_watch, member(2)).await;
    let took = started.elapsed();
    println!("SC-001: the link open and the hellos agreed over cygnus in {:.1} ms", took.as_secs_f64() * 1e3);
    assert!(took < Duration::from_millis(200), "SC-001: {took:?}, not under 200 ms");
}

/// A message each way, then a close from one end: every message arrives, in order, before the link
/// closes on both ends; the closing end hears nothing more, the other end hears the peer ended it.
#[tokio::test]
async fn messages_arrive_before_the_link_closes() {
    let (first, second) = (endpoint(1, 2, None, true).await, endpoint(2, 1, None, true).await);
    let (one, mut ones) = adapter(&first);
    let (two, mut twos) = adapter(&second);
    one.dial(&reach(&second));
    let near = opened(&mut ones, member(2), true).await;
    let far = opened(&mut twos, member(1), false).await;

    one.send(near, b"one".to_vec()).expect("queued");
    one.send(near, b"two".to_vec()).expect("queued");
    two.send(far, b"back".to_vec()).expect("queued");
    assert_eq!(message(&mut twos, far).await, b"one");
    assert_eq!(message(&mut twos, far).await, b"two");
    assert_eq!(message(&mut ones, near).await, b"back");

    one.send(near, b"last".to_vec()).expect("queued");
    one.close(near, &CloseReason::Goodbye);
    assert_eq!(message(&mut twos, far).await, b"last");
    assert_eq!(next(&mut twos).await, LinkEvent::Closed { link: far, reason: CloseReason::Network(ENDED.to_owned()) });
    let after = tokio::time::timeout(Duration::from_millis(500), next(&mut ones)).await;
    assert!(after.is_err(), "the closing end hears nothing more: {after:?}");
    assert!(one.send(near, b"late".to_vec()).is_err(), "a closed link takes nothing");
}

/// An adapter on the members' protocol over an endpoint that does not serve it: a dial fails at once,
/// naming the protocol (research R2).
#[tokio::test]
async fn a_protocol_not_served_fails_the_dial() {
    let (first, second) = (endpoint(1, 2, None, false).await, endpoint(2, 1, None, true).await);
    let (one, mut ones) = adapter(&first);
    let target = reach(&second);
    one.dial(&target);
    match next(&mut ones).await {
        LinkEvent::DialFailed { address, cause } => {
            assert_eq!(address, target);
            assert!(cause.contains("members' protocol"), "the cause names the protocol: {cause}");
        }
        other => panic!("a failed dial, not {other:?}"),
    }
}

/// A dial whose address names no locator finds the peer through the record the members' table holds
/// for its key (research R3): the network's root signed its record, the other member took it.
#[tokio::test]
async fn a_dial_with_no_locator_goes_through_the_table() {
    let root = endpoint(1, 2, None, true).await;
    let other = endpoint(2, 1, Some(1), true).await;
    let record = root.members().own().now().expect("the root's own record");
    other.members().take(&record).expect("the root's record taken");
    let (_accepting, mut roots) = adapter(&root);
    let (dialing, mut others) = adapter(&other);
    dialing.dial(&address(member(1), &[]));
    opened(&mut others, member(1), true).await;
    opened(&mut roots, member(2), false).await;
}

/// A link opened reports its round-trip time and its path, direct on loopback, on both ends (research
/// R8).
#[tokio::test]
async fn a_link_reports_its_time_and_its_path() {
    let (first, second) = (endpoint(1, 2, None, true).await, endpoint(2, 1, None, true).await);
    let (one, mut ones) = adapter(&first);
    let (_two, mut twos) = adapter(&second);
    one.dial(&reach(&second));
    for receiver in [&mut ones, &mut twos] {
        let mut seen = (false, false);
        while seen != (true, true) {
            match tokio::time::timeout(STEP, receiver.next()).await.expect("an event in time").expect("the adapter reporting") {
                LinkEvent::Rtt { .. } => seen.0 = true,
                LinkEvent::Path { class, .. } => {
                    assert_eq!(class, PathClass::Direct);
                    seen.1 = true;
                }
                LinkEvent::Opened { .. } => {}
                other => panic!("the opening and its measures, not {other:?}"),
            }
        }
    }
}

/// What waits on a link is bounded — 64 messages, then 256 KiB —, each refusal naming its bound and
/// giving the message back, the link open, which says it takes more once drained to half (research
/// R5; `specs/001-links` FR-016); a stream a peer opens with another tag closes its connection
/// (research R4).
#[tokio::test]
async fn what_waits_is_bounded_and_another_stream_is_refused() {
    let (first, second) = (endpoint(1, 2, None, true).await, endpoint(2, 1, None, true).await);
    let (one, mut ones) = adapter(&first);
    let (_two, mut twos) = adapter(&second);
    one.dial(&reach(&second));
    let near = opened(&mut ones, member(2), true).await;
    let far = opened(&mut twos, member(1), false).await;

    // The test's runtime has one thread: the link's writer runs only once the test waits.
    for _ in 0..QUEUE {
        one.send(near, vec![7]).expect("within the bound");
    }
    let refused = one.send(near, vec![7]).expect_err("past 64 messages");
    assert!(refused.cause.contains("64 messages"), "{refused}");
    assert_eq!(refused.full, Some(vec![7]), "full, the message given back");
    for _ in 0..QUEUE {
        assert_eq!(message(&mut twos, far).await, [7]);
    }
    assert_eq!(next(&mut ones).await, LinkEvent::Ready { link: near });
    for _ in 0..4 {
        one.send(near, vec![9; 64 * 1024]).expect("within the bound");
    }
    let refused = one.send(near, vec![9]).expect_err("past 256 KiB");
    assert!(refused.cause.contains("262144"), "{refused}");
    assert_eq!(refused.full, Some(vec![9]));

    let connection = second.dial_members(identity(1).public_key(), &first.local()).await.expect("a connection");
    let _stream = connection.open(7).await.expect("a stream");
    let ended = tokio::time::timeout(STEP, connection.closed()).await.expect("closed in time");
    assert!(matches!(ended, Ended::Closed { code: CODE, by_peer: true }), "closed by the adapter: {ended:?}");
}

/// A thousand messages of 1 KiB published at once over cygnus: the link fills and drains, stays
/// open, and the other host applies every message once (`specs/001-links` FR-016; research R12 of
/// `specs/003-messages`).
#[tokio::test]
async fn a_burst_keeps_its_links() {
    let (first, second) = (endpoint(1, 2, None, true).await, endpoint(2, 1, None, true).await);
    let (one, ones) = adapter(&first);
    let (two, twos) = adapter(&second);
    let first_host = Host::start(one, ones, Seeded::new(1), Throwaway::new(1), 1).expect("a host");
    let second_host = Host::start(two, twos, Seeded::new(2), Throwaway::new(2), 1).expect("a host");
    let first_group = first_host.join(Config::new(GROUP), Box::new(Everyone)).await.expect("joined");
    let mut first_watch = first_group.subscribe().await.expect("a subscription");
    let mut config = Config::new(GROUP);
    config.contacts = vec![Member { key: member(1), address: reach(&first) }];
    let second_group = second_host.join(config, Box::new(Everyone)).await.expect("joined");
    let mut second_watch = second_group.subscribe().await.expect("a subscription");
    neighbour(&mut second_watch, member(1)).await;
    neighbour(&mut first_watch, member(2)).await;

    let first_group = Arc::new(first_group);
    let publishing: Vec<_> = (0..1_000)
        .map(|_| {
            let group = Arc::clone(&first_group);
            tokio::spawn(async move { group.publish(vec![7; 1024], None).await.expect("published") })
        })
        .collect();
    let mut applied = std::collections::BTreeSet::new();
    while applied.len() < 1_000 {
        let event = tokio::time::timeout(Duration::from_secs(30), second_watch.next()).await;
        match event.expect("every message in time").expect("the host running") {
            GroupEvent::Message { name, .. } => assert!(applied.insert(name.sequence), "{name:?} applied twice"),
            GroupEvent::NeighbourDropped { member, why } => panic!("{member} dropped: {why:?}"),
            _ => {}
        }
    }
    for published in publishing {
        published.await.expect("a publisher");
    }
    let counts = first_group.counts().await.expect("counts");
    println!("a burst of a thousand: {} bodies sent as their names", counts.messages.bodies_named);
}

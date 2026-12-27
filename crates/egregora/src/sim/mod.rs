//! The simulated network (`specs/001-links` FR-011; research R7).
//!
//! A discrete-event simulation: a queue of events by simulated time, then by order of insertion;
//! every member a [`Router`] of the core; paths with a delay the test sets, cuts and partitions
//! applied as events; each optional capability declared or withheld for the whole network; and one
//! seeded generator for every draw, the network's and every member's. It never reads a clock and
//! never spawns a task, so one seed gives one run. It keeps the contract: a link names its peer's
//! key, delivers whole messages in order, and reports its opening and its closing with the reason;
//! it never fills.
//!
//! No key is born in it: each member signs with the signer the test hands it, over a key the test
//! may draw from the network's generator ([`Network::secret`]); its judge takes every member unless
//! the test gives another (research R17 of `specs/003-messages`).

use std::collections::{BTreeMap, BTreeSet};

use crate::contract::{
    Action, Address, Capabilities, CloseReason, GroupId, LinkEvent, LinkId, Member, MemberKey, PathClass, StartError,
};
use crate::core::{Config, Counts, GroupEvent, Input, JoinError, Router, Views};
use crate::messages::{Judge, Name, PublishError, SendToError, Signer, Verdict};
use crate::random::{Random, Seeded};
use crate::wire::{self, Kind, Message};

/// A judge that takes every member: the simulated network's, unless the test gives another.
#[derive(Debug, Clone, Copy, Default)]
pub struct Everyone;

impl Judge for Everyone {
    /// Every member belongs.
    fn judge(&self, _: &MemberKey, _: Option<&[u8]>) -> Verdict {
        Verdict::Member
    }
}

/// The delay of a path the test did not set, in milliseconds.
pub const DEFAULT_DELAY: u64 = 10;

/// Something a member said, when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// The simulated instant, in milliseconds.
    pub at: u64,
    /// The member.
    pub member: MemberKey,
    /// The group.
    pub group: GroupId,
    /// What it said.
    pub event: GroupEvent,
}

/// One step of a run, kept while tracing is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Traced {
    /// An input reached a member.
    Input {
        /// The instant.
        at: u64,
        /// The member.
        member: MemberKey,
        /// The input.
        input: Input,
    },
    /// A member sent a message on a link.
    Sent {
        /// The instant.
        at: u64,
        /// The member.
        member: MemberKey,
        /// The link.
        link: LinkId,
        /// The bytes.
        bytes: Vec<u8>,
    },
}

/// An event waiting in the queue.
enum Event {
    /// An input reaches a member.
    Input { to: MemberKey, input: Input },
    /// A dial reaches the member the address names, or no one.
    Dial { from: MemberKey, address: Address },
}

/// What the test makes a member do to every message it sends.
type Tamper = Box<dyn FnMut(&mut Vec<u8>)>;

/// A link between two members.
struct Link {
    ends: [MemberKey; 2],
    open: bool,
}

/// A simulated network of members, each running the core.
pub struct Network {
    now: u64,
    order: u64,
    queue: BTreeMap<(u64, u64), Event>,
    random: Seeded,
    capabilities: Capabilities,
    hosts: BTreeMap<MemberKey, Router>,
    signers: BTreeMap<MemberKey, Box<dyn Signer>>,
    addresses: BTreeMap<Address, MemberKey>,
    links: BTreeMap<LinkId, Link>,
    delays: BTreeMap<(MemberKey, MemberKey), u64>,
    delay: u64,
    sides: Option<Vec<BTreeSet<MemberKey>>>,
    said: Vec<Said>,
    traced: Option<Vec<Traced>>,
    next_link: u64,
    next_member: u64,
    sent: u64,
    /// The bodies each message crossed links in, by its name.
    carried: BTreeMap<Name, u64>,
    /// What the test makes members do to what they send: members that alter what they pass on.
    tampers: BTreeMap<MemberKey, Tamper>,
}

impl Network {
    /// An empty network whose links declare `capabilities`, drawing from `seed` — refused when a
    /// required capability is withheld, naming each (001 FR-002).
    pub fn new(seed: u64, capabilities: Capabilities) -> Result<Network, StartError> {
        capabilities.check()?;
        Ok(Network {
            now: 0,
            order: 0,
            queue: BTreeMap::new(),
            random: Seeded::new(seed),
            capabilities,
            hosts: BTreeMap::new(),
            signers: BTreeMap::new(),
            addresses: BTreeMap::new(),
            links: BTreeMap::new(),
            delays: BTreeMap::new(),
            delay: DEFAULT_DELAY,
            sides: None,
            said: Vec::new(),
            traced: None,
            next_link: 0,
            next_member: 0,
            sent: 0,
            carried: BTreeMap::new(),
            tampers: BTreeMap::new(),
        })
    }

    /// Queues an event at an instant, after every event already queued for that instant.
    fn schedule(&mut self, at: u64, event: Event) {
        self.order += 1;
        self.queue.insert((at.max(self.now), self.order), event);
    }

    /// Queues an input for a member.
    fn deliver(&mut self, at: u64, to: MemberKey, input: Input) {
        self.schedule(at, Event::Input { to, input });
    }

    /// The delay of the path between two members.
    fn delay_between(&self, a: MemberKey, b: MemberKey) -> u64 {
        let pair = if a < b { (a, b) } else { (b, a) };
        self.delays.get(&pair).copied().unwrap_or(self.delay)
    }

    /// The side of a partition a member is on; members no side names are together.
    fn side(&self, member: MemberKey) -> usize {
        self.sides.as_ref().and_then(|sides| sides.iter().position(|side| side.contains(&member))).unwrap_or(usize::MAX)
    }

    /// Whether two members, both running, can reach each other.
    fn reachable(&self, a: MemberKey, b: MemberKey) -> bool {
        self.hosts.contains_key(&a) && self.hosts.contains_key(&b) && self.side(a) == self.side(b)
    }

    /// Closes an open link at once on both ends, for a reason neither end chose.
    fn sever(&mut self, id: LinkId, cause: &str) {
        let Some(link) = self.links.get_mut(&id).filter(|link| link.open) else {
            return;
        };
        link.open = false;
        let ends = link.ends;
        for end in ends {
            let reason = CloseReason::Network(cause.to_string());
            self.deliver(self.now, end, Input::Link(LinkEvent::Closed { link: id, reason }));
        }
    }

    /// Delivers what an adapter reports once a link opened at one end: the opening, then the
    /// optional measures the network declares.
    fn opened(&mut self, at: u64, to: MemberKey, id: LinkId, peer: MemberKey, address: Address, dialed: bool) {
        let event = LinkEvent::Opened { link: id, peer: Some(peer), address, dialed };
        self.deliver(at, to, Input::Link(event));
        if self.capabilities.rtt {
            let ms = 2 * self.delay_between(to, peer);
            self.deliver(at, to, Input::Link(LinkEvent::Rtt { link: id, ms }));
        }
        if self.capabilities.path_class {
            self.deliver(at, to, Input::Link(LinkEvent::Path { link: id, class: PathClass::Direct }));
        }
    }

    /// The other end of an open link one member holds.
    fn other_end(&self, id: LinkId, from: MemberKey) -> Option<MemberKey> {
        let link = self.links.get(&id).filter(|link| link.open)?;
        match link.ends {
            [a, b] if a == from => Some(b),
            [a, b] if b == from => Some(a),
            _ => None,
        }
    }

    /// Carries out what a member's core asked for.
    fn apply(&mut self, from: MemberKey, actions: Vec<Action>) {
        for action in actions {
            match action {
                Action::Dial(address) => {
                    let target = self.addresses.get(&address).copied();
                    let delay = target.map_or(self.delay, |target| self.delay_between(from, target));
                    self.schedule(self.now + delay, Event::Dial { from, address });
                }
                Action::Send { link, mut bytes } => {
                    if let Some(tamper) = self.tampers.get_mut(&from) {
                        tamper(&mut bytes);
                    }
                    if wire::kind_of(&bytes) == Some(Kind::Signed)
                        && let Ok(wire::Decoded { message: Message::Signed(body), .. }) = wire::decode(&bytes)
                    {
                        let name = Name { origin: body.origin, incarnation: body.incarnation, sequence: body.sequence };
                        *self.carried.entry(name).or_default() += 1;
                    }
                    if let Some(traced) = &mut self.traced {
                        traced.push(Traced::Sent { at: self.now, member: from, link, bytes: bytes.clone() });
                    }
                    self.sent += 1;
                    let Some(other) = self.other_end(link, from) else {
                        continue;
                    };
                    let at = self.now + self.delay_between(from, other);
                    self.deliver(at, other, Input::Link(LinkEvent::Message { link, bytes }));
                }
                Action::Close { link, reason } => {
                    let Some(other) = self.other_end(link, from) else {
                        continue;
                    };
                    if let Some(open) = self.links.get_mut(&link) {
                        open.open = false;
                    }
                    let at = self.now + self.delay_between(from, other);
                    self.deliver(at, other, Input::Link(LinkEvent::Closed { link, reason }));
                }
                Action::Timer { at, what } => self.deliver(at, from, Input::Timer(what)),
                Action::Event { group, event } => self.said.push(Said { at: self.now, member: from, group, event }),
            }
        }
    }

    /// A dial reached its address: a link opens on both ends, or the dial fails.
    fn arrive(&mut self, from: MemberKey, address: Address) {
        let Some(own) = self.hosts.get(&from).map(|router| router.own().address.clone()) else {
            return;
        };
        let target = self.addresses.get(&address).copied().filter(|target| self.reachable(from, *target));
        let Some(target) = target else {
            let cause = "no member answers at this address".to_string();
            let delay = self.delay;
            self.deliver(self.now + delay, from, Input::Link(LinkEvent::DialFailed { address, cause }));
            return;
        };
        self.next_link += 1;
        let id = LinkId(self.next_link);
        self.links.insert(id, Link { ends: [from, target], open: true });
        let delay = self.delay_between(from, target);
        self.opened(self.now, target, id, from, own, false);
        self.opened(self.now + delay, from, id, target, address, true);
    }

    /// Runs one queued event.
    fn step(&mut self, event: Event) {
        match event {
            Event::Dial { from, address } => self.arrive(from, address),
            Event::Input { to, input } => {
                if let Some(traced) = &mut self.traced {
                    traced.push(Traced::Input { at: self.now, member: to, input: input.clone() });
                }
                let Some(router) = self.hosts.get_mut(&to) else {
                    return;
                };
                router.handle(self.now, &mut self.random, input);
                let actions = router.take_actions();
                self.apply(to, actions);
            }
        }
    }

    /// Forgets a member that stopped.
    fn stop(&mut self, member: MemberKey) {
        if let Some(router) = self.hosts.remove(&member) {
            self.addresses.remove(&router.own().address);
        }
        self.signers.remove(&member);
    }

    /// Runs one call of the application into a member's router, then carries out what it asked
    /// for; `None` when the member is not running.
    fn call<T>(&mut self, member: MemberKey, call: impl FnOnce(&mut Router, u64, &mut Seeded, &dyn Signer) -> T) -> Option<T> {
        let router = self.hosts.get_mut(&member)?;
        let signer = self.signers.get(&member)?;
        let given = call(router, self.now, &mut self.random, signer.as_ref());
        let actions = router.take_actions();
        self.apply(member, actions);
        Some(given)
    }

    /// Joins a member to one more group, with a judge of its own.
    pub fn join_judged(&mut self, member: MemberKey, config: Config, judge: Box<dyn Judge>) -> Result<(), JoinError> {
        let joined = self.call(member, |router, now, random, _| router.join(now, random, config, judge));
        joined.unwrap_or(Err(JoinError::Stopped))
    }

    /// Joins a member to one more group, whose judge takes every member.
    pub fn join(&mut self, member: MemberKey, config: Config) -> Result<(), JoinError> {
        self.join_judged(member, config, Box::new(Everyone))
    }

    /// The secret of a throwaway key, drawn from the network's generator, for a signer the test
    /// makes: one seed, one run.
    pub fn secret(&mut self) -> [u8; 32] {
        let mut secret = [0; 32];
        for chunk in secret.chunks_mut(8) {
            chunk.copy_from_slice(&self.random.next_u64().to_le_bytes());
        }
        secret
    }

    /// Adds a member signing with `signer`, in `incarnation`, joined to the group of `config` with
    /// `judge`; it starts joining through its contacts now. A member that crashed comes back so,
    /// in a greater incarnation.
    pub fn add_with<S: Signer>(
        &mut self,
        config: Config,
        signer: S,
        judge: Box<dyn Judge>,
        incarnation: u64,
    ) -> Result<MemberKey, JoinError> {
        config.validate()?;
        let key = signer.key();
        if self.hosts.contains_key(&key) {
            return Err(JoinError::AlreadyJoined { group: config.group });
        }
        self.next_member += 1;
        let address = Address::new(format!("sim/{}", self.next_member).into_bytes()).unwrap_or_else(|_| unreachable!());
        let router = match Router::new(Member { key, address: address.clone() }, self.capabilities, incarnation) {
            Ok(router) => router,
            Err(StartError::Incarnation) => {
                let range = "1 or more";
                return Err(JoinError::Config(crate::core::ConfigError { option: "incarnation", value: 0, range }));
            }
            Err(_) => unreachable!("the network checked its capabilities when it was made"),
        };
        self.hosts.insert(key, router);
        self.signers.insert(key, Box::new(signer));
        self.addresses.insert(address, key);
        if self.capabilities.interfaces {
            self.deliver(self.now, key, Input::Link(LinkEvent::Interfaces { up: true }));
        }
        self.join_judged(key, config, judge)?;
        Ok(key)
    }

    /// Adds a member signing with `signer`, in incarnation 1, joined to the group of `config`, whose
    /// judge takes every member; it starts joining through its contacts now.
    pub fn add<S: Signer>(&mut self, config: Config, signer: S) -> Result<MemberKey, JoinError> {
        self.add_with(config, signer, Box::new(Everyone), 1)
    }

    /// A member publishes a body to a group, with a content name when given.
    pub fn publish(&mut self, member: MemberKey, group: GroupId, body: Vec<u8>, content: Option<Vec<u8>>) -> Result<Name, PublishError> {
        let published = self.call(member, |router, now, random, signer| router.publish(now, random, group, signer, body, content));
        published.unwrap_or(Err(PublishError::Stopped))
    }

    /// A member sends a body to one neighbour of a group.
    pub fn send(&mut self, member: MemberKey, group: GroupId, to: MemberKey, body: Vec<u8>) -> Result<(), SendToError> {
        let sent = self.call(member, |router, now, random, _| router.send(now, random, group, to, body));
        sent.unwrap_or(Err(SendToError::Stopped))
    }

    /// A member changes its credential in a group.
    pub fn credential(&mut self, member: MemberKey, group: GroupId, credential: Option<Vec<u8>>) -> Result<(), JoinError> {
        let changed = self.call(member, |router, now, random, _| router.credential(now, random, group, credential));
        changed.unwrap_or(Err(JoinError::Stopped))
    }

    /// A member's judge changed: every origin of the group is judged again.
    pub fn judge_again(&mut self, member: MemberKey, group: GroupId) -> Result<(), JoinError> {
        let judged = self.call(member, |router, now, random, _| router.judge_again(now, random, group));
        judged.unwrap_or(Err(JoinError::Stopped))
    }

    /// Gives a member's group contacts.
    pub fn contacts(&mut self, member: MemberKey, group: GroupId, members: Vec<Member>) -> Result<(), JoinError> {
        let given = self.call(member, |router, now, random, _| router.contacts(now, random, group, members));
        given.unwrap_or(Err(JoinError::Stopped))
    }

    /// A member leaves every group on purpose, saying goodbye, and stops.
    pub fn leave(&mut self, member: MemberKey) {
        let Some(router) = self.hosts.get_mut(&member) else {
            return;
        };
        for group in router.groups() {
            let _ = router.leave(self.now, &mut self.random, group);
        }
        let actions = router.take_actions();
        self.apply(member, actions);
        self.stop(member);
    }

    /// A member stops without a word: its host dies, and every link it held closes at the other
    /// end after the path's delay.
    pub fn crash(&mut self, member: MemberKey) {
        let held: Vec<(LinkId, MemberKey)> = self
            .links
            .iter()
            .filter(|(_, link)| link.open && link.ends.contains(&member))
            .map(|(id, link)| (*id, if link.ends[0] == member { link.ends[1] } else { link.ends[0] }))
            .collect();
        for (id, other) in held {
            if let Some(link) = self.links.get_mut(&id) {
                link.open = false;
            }
            let reason = CloseReason::Network("the peer stopped".to_string());
            let at = self.now + self.delay_between(member, other);
            self.deliver(at, other, Input::Link(LinkEvent::Closed { link: id, reason }));
        }
        self.stop(member);
    }

    /// Sets the delay of the path between two members, both ways, in milliseconds.
    pub fn link(&mut self, a: MemberKey, b: MemberKey, delay_ms: u64) {
        let pair = if a < b { (a, b) } else { (b, a) };
        self.delays.insert(pair, delay_ms);
    }

    /// Sets the delay of every path the test did not set, in milliseconds.
    pub fn delay_all(&mut self, delay_ms: u64) {
        self.delay = delay_ms;
    }

    /// Cuts every link between two members: both ends see it close at once.
    pub fn cut(&mut self, a: MemberKey, b: MemberKey) {
        let between: Vec<LinkId> = self
            .links
            .iter()
            .filter(|(_, link)| link.open && link.ends.contains(&a) && link.ends.contains(&b))
            .map(|(id, _)| *id)
            .collect();
        for id in between {
            self.sever(id, "cut");
        }
    }

    /// Splits the members into sides: every link across closes at once on both ends, and dials
    /// across fail, until [`Network::heal`]. Members no side names are together.
    pub fn partition(&mut self, sides: &[&[MemberKey]]) {
        self.sides = Some(sides.iter().map(|side| side.iter().copied().collect()).collect());
        let across: Vec<LinkId> = self
            .links
            .iter()
            .filter(|(_, link)| link.open && self.side(link.ends[0]) != self.side(link.ends[1]))
            .map(|(id, _)| *id)
            .collect();
        for id in across {
            self.sever(id, "partitioned");
        }
    }

    /// Ends the partition: dials across succeed again.
    pub fn heal(&mut self) {
        self.sides = None;
    }

    /// Runs the network for `ms` simulated milliseconds.
    pub fn run_for(&mut self, ms: u64) {
        let until = self.now + ms;
        while let Some(entry) = self.queue.first_entry() {
            let (at, _) = *entry.key();
            if at > until {
                break;
            }
            let event = entry.remove();
            self.now = at;
            self.step(event);
        }
        self.now = until;
    }

    /// Keeps every input and every message sent from now on, for [`Network::traced`].
    pub fn trace(&mut self) {
        self.traced = Some(Vec::new());
    }

    /// The simulated instant, in milliseconds.
    pub fn now(&self) -> u64 {
        self.now
    }

    /// Everything the members said, in order.
    pub fn events(&self) -> &[Said] {
        &self.said
    }

    /// Every input and message sent since tracing started.
    pub fn traced(&self) -> &[Traced] {
        self.traced.as_deref().unwrap_or(&[])
    }

    /// The messages sent so far, on every link.
    pub fn sent(&self) -> u64 {
        self.sent
    }

    /// The links a message's body crossed so far, by its name.
    pub fn carried(&self, name: &Name) -> u64 {
        self.carried.get(name).copied().unwrap_or(0)
    }

    /// Makes a member alter every message it sends from now on, as `tamper` says: a member that
    /// forges what it passes on. Its links still name it; only the bytes change.
    pub fn tamper(&mut self, member: MemberKey, tamper: impl FnMut(&mut Vec<u8>) + 'static) {
        self.tampers.insert(member, Box::new(tamper));
    }

    /// A running member, as others reach it.
    pub fn member(&self, key: MemberKey) -> Option<Member> {
        self.hosts.get(&key).map(|router| router.own().clone())
    }

    /// The running members, in order of their keys.
    pub fn members(&self) -> Vec<MemberKey> {
        self.hosts.keys().copied().collect()
    }

    /// A member's views in a group.
    pub fn views(&self, member: MemberKey, group: GroupId) -> Option<Views> {
        self.hosts.get(&member)?.views(group)
    }

    /// What a member's group counted.
    pub fn counts(&self, member: MemberKey, group: GroupId) -> Option<Counts> {
        self.hosts.get(&member)?.counts(group)
    }

    /// The groups a member belongs to.
    pub fn groups(&self, member: MemberKey) -> Vec<GroupId> {
        self.hosts.get(&member).map(Router::groups).unwrap_or_default()
    }

    /// The round-trip time and path class a member recorded for a link.
    pub fn measures(&self, member: MemberKey, link: LinkId) -> Option<(Option<u64>, Option<PathClass>)> {
        self.hosts.get(&member)?.measures(link)
    }
}

#[cfg(test)]
mod tests;

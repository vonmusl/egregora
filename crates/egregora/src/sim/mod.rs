//! The simulated network (`specs/001-links` FR-011; research R7).
//!
//! A discrete-event simulation: a queue of events by simulated time, then by order of insertion;
//! every member a [`Router`] of the core; paths with a delay the test sets, cuts and partitions
//! applied as events; each optional capability declared or withheld for the whole network; and one
//! seeded generator for every draw, the network's and every member's. It never reads a clock and
//! never spawns a task, so one seed gives one run. It keeps the contract: a link names its peer's
//! key, delivers whole messages in order, and reports its opening and its closing with the reason.

use std::collections::{BTreeMap, BTreeSet};

use crate::contract::{
    Action, Address, Capabilities, CloseReason, GroupId, LinkEvent, LinkId, Member, MemberKey, PathClass, StartError,
};
use crate::core::{Config, Counts, GroupEvent, Input, JoinError, Router, Views};
use crate::random::{Random, Seeded};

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
                Action::Send { link, bytes } => {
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
    }

    /// Joins a member to one more group.
    pub fn join(&mut self, member: MemberKey, config: Config) -> Result<(), JoinError> {
        let Some(router) = self.hosts.get_mut(&member) else {
            return Err(JoinError::Stopped);
        };
        router.join(self.now, &mut self.random, config)?;
        let actions = router.take_actions();
        self.apply(member, actions);
        Ok(())
    }

    /// Adds a member with a throwaway key, joined to the group of `config`, which starts joining
    /// through its contacts now.
    pub fn add(&mut self, config: Config) -> Result<MemberKey, JoinError> {
        config.validate()?;
        let mut key = [0; 32];
        for chunk in key.chunks_mut(8) {
            chunk.copy_from_slice(&self.random.next_u64().to_le_bytes());
        }
        let key = MemberKey(key);
        self.next_member += 1;
        let address = Address::new(format!("sim/{}", self.next_member).into_bytes()).unwrap_or_else(|_| unreachable!());
        let router = Router::new(Member { key, address: address.clone() }, self.capabilities);
        let Ok(router) = router else {
            unreachable!("the network checked its capabilities when it was made");
        };
        self.hosts.insert(key, router);
        self.addresses.insert(address, key);
        if self.capabilities.interfaces {
            self.deliver(self.now, key, Input::Link(LinkEvent::Interfaces { up: true }));
        }
        self.join(key, config)?;
        Ok(key)
    }

    /// Gives a member's group contacts.
    pub fn contacts(&mut self, member: MemberKey, group: GroupId, members: Vec<Member>) -> Result<(), JoinError> {
        let Some(router) = self.hosts.get_mut(&member) else {
            return Err(JoinError::Stopped);
        };
        router.contacts(self.now, &mut self.random, group, members)?;
        let actions = router.take_actions();
        self.apply(member, actions);
        Ok(())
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

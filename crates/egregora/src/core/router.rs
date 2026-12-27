//! A member's groups over one adapter (`specs/001-links` FR-013).
//!
//! The adapter reports links, not groups: a link this member dialed belongs to the group that
//! asked for the dial; a link a peer dialed waits, unowned, for the peer's hello, which names its
//! group — another group's closes the link. From then on each link belongs to one group, carries
//! only its messages, and every action a group asks for passes through here on its way out.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::contract::{
    Action, Address, Capabilities, CloseReason, GroupId, LinkEvent, LinkId, Member, MemberKey, StartError, TimerKind,
};
use crate::core::links::{HELLO_DEADLINE, Hops, MAX_LINKS};
use crate::core::{Config, ConfigError, Counts, Ctx, Group, JoinError, MAX_CONTACTS, Views};
use crate::messages::{Judge, Name, PublishError, SendToError, Signer};
use crate::random::Random;
use crate::wire::{self, Cause, Decoded, MAX_MESSAGE, Message};

/// What the router takes in, besides the application's calls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// Something the adapter reported.
    Link(LinkEvent),
    /// A timer that fired.
    Timer(TimerKind),
    /// The adapter refused messages on a link for being full, and gave them back, in the order they
    /// were sent (`specs/001-links` FR-016).
    Full {
        /// The link.
        link: LinkId,
        /// The messages, encoded.
        messages: Vec<Vec<u8>>,
    },
}

/// A link a peer dialed, whose hello is awaited.
struct Waiting {
    peer: Option<MemberKey>,
    address: Address,
}

/// A member's groups, and the links between them and the adapter. It does no input or output:
/// it takes [`Input`]s and calls, and gives [`Action`]s (001 FR-001).
pub struct Router {
    own: Member,
    capabilities: Capabilities,
    hops: Hops,
    groups: BTreeMap<GroupId, Group>,
    owners: BTreeMap<LinkId, GroupId>,
    lobby: BTreeMap<LinkId, Waiting>,
    dials: Vec<(Address, GroupId)>,
    interfaces: Option<bool>,
    actions: Vec<Action>,
}

impl Router {
    /// A router for this member, `own`, in its `incarnation`, over an adapter that declared
    /// `capabilities` — refused when a required capability is missing, naming each, or when the
    /// incarnation is 0 (001 FR-002, FR-015).
    pub fn new(own: Member, capabilities: Capabilities, incarnation: u64) -> Result<Router, StartError> {
        capabilities.check()?;
        if incarnation == 0 {
            return Err(StartError::Incarnation);
        }
        Ok(Router {
            own,
            capabilities,
            hops: Hops::new(incarnation),
            groups: BTreeMap::new(),
            owners: BTreeMap::new(),
            lobby: BTreeMap::new(),
            dials: Vec::new(),
            interfaces: None,
            actions: Vec::new(),
        })
    }

    /// Notes what the actions a group just asked for change here: a dial is remembered for the
    /// group, a closed link forgotten.
    fn track(&mut self, group: GroupId, from: usize) {
        for action in &self.actions[from..] {
            match action {
                Action::Dial(address) => self.dials.push((address.clone(), group)),
                Action::Close { link, .. } => {
                    self.owners.remove(link);
                }
                _ => {}
            }
        }
    }

    /// Runs one call into a group's core — ended by the group's own end of a call —, then tracks the
    /// actions it asked for, giving back what the call gave.
    fn run<T>(&mut self, now: u64, random: &mut dyn Random, group: GroupId, call: impl FnOnce(&mut Group, &mut Ctx<'_>) -> T) -> Option<T> {
        let from = self.actions.len();
        let core = self.groups.get_mut(&group)?;
        let mut cx = Ctx { now, random, capabilities: self.capabilities, hops: &mut self.hops, out: &mut self.actions };
        let given = call(core, &mut cx);
        core.after(&mut cx);
        self.track(group, from);
        Some(given)
    }

    /// Closes a link before it belongs to any group.
    fn turn_away(&mut self, link: LinkId, reason: CloseReason) {
        self.actions.push(Action::Close { link, reason });
    }

    /// A link a peer dialed opened: it waits for the peer's hello, unless it names no key or this
    /// member's own, or too many wait already.
    fn waiting(&mut self, now: u64, link: LinkId, peer: Option<MemberKey>, address: Address) {
        if peer.is_none() {
            return self.turn_away(link, CloseReason::NoPeerKey);
        }
        if peer == Some(self.own.key) {
            return self.turn_away(link, CloseReason::OwnKey);
        }
        if self.lobby.len() >= MAX_LINKS {
            return self.turn_away(link, CloseReason::TooManyLinks { limit: MAX_LINKS });
        }
        self.lobby.insert(link, Waiting { peer, address });
        self.actions.push(Action::Timer { at: now + HELLO_DEADLINE, what: TimerKind::Hello(link) });
    }

    /// The first message on a waiting link: a hello for one of this member's groups hands the link
    /// to it; anything else closes it, naming why.
    fn hello(&mut self, now: u64, random: &mut dyn Random, link: LinkId, bytes: Vec<u8>) {
        let Some(waiting) = self.lobby.remove(&link) else {
            return;
        };
        if bytes.len() > MAX_MESSAGE {
            return self.turn_away(link, CloseReason::TooLarge { size: bytes.len(), limit: MAX_MESSAGE });
        }
        match wire::decode(&bytes) {
            Ok(Decoded { message: Message::Hello { group, .. }, .. }) if self.groups.contains_key(&group) => {
                self.owners.insert(link, group);
                self.run(now, random, group, |core, cx| {
                    core.opened(cx, link, waiting.peer, waiting.address, false);
                    core.message(cx, link, &bytes);
                });
            }
            Ok(Decoded { message: Message::Hello { group, .. }, .. }) => self.turn_away(link, CloseReason::OtherGroup { theirs: group }),
            Ok(Decoded { message, .. }) => {
                let error = wire::Error { kind: message.kind(), offset: 0, cause: Cause::OutOfOrder };
                self.turn_away(link, CloseReason::Malformed { error });
            }
            Err(error) => self.turn_away(link, CloseReason::Malformed { error }),
        }
    }

    /// Hands an adapter's report to the group it concerns.
    fn link_event(&mut self, now: u64, random: &mut dyn Random, event: LinkEvent) {
        match event {
            LinkEvent::Opened { link, peer, address, dialed } => {
                let asked = if dialed { self.dials.iter().position(|(dialed, _)| *dialed == address) } else { None };
                match asked {
                    Some(at) => {
                        let (_, group) = self.dials.remove(at);
                        self.owners.insert(link, group);
                        self.run(now, random, group, |core, cx| core.opened(cx, link, peer, address, true));
                    }
                    None => self.waiting(now, link, peer, address),
                }
            }
            LinkEvent::Message { link, bytes } => match self.owners.get(&link).copied() {
                Some(group) => {
                    self.run(now, random, group, |core, cx| core.message(cx, link, &bytes));
                }
                None => self.hello(now, random, link, bytes),
            },
            LinkEvent::Closed { link, reason } => {
                self.lobby.remove(&link);
                if let Some(group) = self.owners.remove(&link) {
                    self.run(now, random, group, |core, cx| core.closed(cx, link, reason));
                }
            }
            LinkEvent::DialFailed { address, cause } => {
                if let Some(at) = self.dials.iter().position(|(dialed, _)| *dialed == address) {
                    let (_, group) = self.dials.remove(at);
                    self.run(now, random, group, |core, cx| core.dial_failed(cx, &address, cause));
                }
            }
            LinkEvent::Rtt { link, ms } => {
                if let Some(core) = self.owners.get(&link).and_then(|group| self.groups.get_mut(group)) {
                    core.rtt(link, ms);
                }
            }
            LinkEvent::Path { link, class } => {
                if let Some(core) = self.owners.get(&link).and_then(|group| self.groups.get_mut(group)) {
                    core.path(link, class);
                }
            }
            LinkEvent::Interfaces { up } => self.interfaces = Some(up),
            LinkEvent::Ready { link } => {
                if let Some(group) = self.owners.get(&link).copied() {
                    self.run(now, random, group, |core, cx| core.ready(cx, link));
                }
            }
        }
    }

    /// Hands a timer to the group it belongs to; a waiting link whose hello did not come closes.
    fn timer(&mut self, now: u64, random: &mut dyn Random, what: TimerKind) {
        let group = match what {
            TimerKind::Hello(link) | TimerKind::Answer(link) => {
                if matches!(what, TimerKind::Hello(_)) && self.lobby.remove(&link).is_some() {
                    return self.turn_away(link, CloseReason::HelloDeadline { limit_ms: HELLO_DEADLINE });
                }
                self.owners.get(&link).copied()
            }
            TimerKind::Redial(group) | TimerKind::Contacts(group) | TimerKind::Spread(group) => Some(group),
        };
        if let Some(group) = group {
            self.run(now, random, group, |core, cx| core.timer(cx, what));
        }
    }

    /// Joins a group, validating its configuration whole first (002 FR-010, 003 FR-017), with the
    /// application's judge of its members (003 FR-004), and starts joining through its contacts.
    pub fn join(&mut self, now: u64, random: &mut dyn Random, config: Config, judge: Box<dyn Judge>) -> Result<(), JoinError> {
        config.validate()?;
        if self.groups.contains_key(&config.group) {
            return Err(JoinError::AlreadyJoined { group: config.group });
        }
        let group = Group::new(&self.own, &config, self.hops.incarnation(), judge);
        self.groups.insert(config.group, group);
        if !config.contacts.is_empty() {
            self.run(now, random, config.group, |core, cx| core.contacts(cx, config.contacts));
        }
        Ok(())
    }

    /// Gives a group contacts: to join through while it holds no neighbour, and to keep in its
    /// reserve.
    pub fn contacts(&mut self, now: u64, random: &mut dyn Random, group: GroupId, members: Vec<Member>) -> Result<(), JoinError> {
        if !self.groups.contains_key(&group) {
            return Err(JoinError::NotJoined { group });
        }
        if members.len() > MAX_CONTACTS {
            return Err(ConfigError { option: "contacts", value: members.len() as u64, range: "at most 64" }.into());
        }
        self.run(now, random, group, |core, cx| core.contacts(cx, members));
        Ok(())
    }

    /// Leaves a group: a goodbye to each neighbour, every link of the group closed, the group
    /// forgotten (002 FR-007).
    pub fn leave(&mut self, now: u64, random: &mut dyn Random, group: GroupId) -> Result<(), JoinError> {
        if !self.groups.contains_key(&group) {
            return Err(JoinError::NotJoined { group });
        }
        self.run(now, random, group, |core, cx| core.leave(cx));
        self.groups.remove(&group);
        self.owners.retain(|_, owner| *owner != group);
        self.dials.retain(|(_, owner)| *owner != group);
        Ok(())
    }

    /// Publishes a body to a group, signed by the member's `signer` (003 FR-001).
    pub fn publish<S: Signer + ?Sized>(
        &mut self,
        now: u64,
        random: &mut dyn Random,
        group: GroupId,
        signer: &S,
        body: Vec<u8>,
        content: Option<Vec<u8>>,
    ) -> Result<Name, PublishError> {
        let published = self.run(now, random, group, |core, cx| core.publish(cx, signer, body, content));
        published.unwrap_or(Err(PublishError::NotJoined { group }))
    }

    /// Sends a body to one neighbour of a group (003 FR-014).
    pub fn send(&mut self, now: u64, random: &mut dyn Random, group: GroupId, to: MemberKey, body: Vec<u8>) -> Result<(), SendToError> {
        let sent = self.run(now, random, group, |core, _| core.send(to, body));
        sent.unwrap_or(Err(SendToError::NotJoined { group }))
    }

    /// Changes the member's credential in a group (003 FR-005).
    pub fn credential(&mut self, now: u64, random: &mut dyn Random, group: GroupId, credential: Option<Vec<u8>>) -> Result<(), JoinError> {
        let changed = self.run(now, random, group, |core, _| core.credential(credential));
        changed.ok_or(JoinError::NotJoined { group })?.map_err(JoinError::from)
    }

    /// Judges every origin of a group again, and the messages held with them (003 FR-004).
    pub fn judge_again(&mut self, now: u64, random: &mut dyn Random, group: GroupId) -> Result<(), JoinError> {
        self.run(now, random, group, |core, cx| core.judge_again(cx)).ok_or(JoinError::NotJoined { group })
    }

    /// Takes in one input.
    pub fn handle(&mut self, now: u64, random: &mut dyn Random, input: Input) {
        match input {
            Input::Link(event) => self.link_event(now, random, event),
            Input::Timer(what) => self.timer(now, random, what),
            Input::Full { link, messages } => {
                if let Some(group) = self.owners.get(&link).copied() {
                    self.run(now, random, group, |core, cx| core.full(cx, link, messages));
                }
            }
        }
    }

    /// The adapter stopped: every link it held closes, for that reason, in every group.
    pub fn stopped(&mut self, now: u64, random: &mut dyn Random) {
        self.lobby.clear();
        self.dials.clear();
        let owned: Vec<(LinkId, GroupId)> = self.owners.iter().map(|(link, group)| (*link, *group)).collect();
        self.owners.clear();
        for (link, group) in owned {
            self.run(now, random, group, |core, cx| core.closed(cx, link, CloseReason::AdapterStopped));
        }
    }

    /// The actions asked for since the last call, in order.
    pub fn take_actions(&mut self) -> Vec<Action> {
        core::mem::take(&mut self.actions)
    }

    /// A group's views, whole.
    pub fn views(&self, group: GroupId) -> Option<Views> {
        self.groups.get(&group).map(Group::views)
    }

    /// What a group counted.
    pub fn counts(&self, group: GroupId) -> Option<Counts> {
        self.groups.get(&group).map(Group::counts)
    }

    /// The groups this member belongs to, in order.
    pub fn groups(&self) -> Vec<GroupId> {
        self.groups.keys().copied().collect()
    }

    /// The group a link belongs to.
    pub fn owner(&self, link: LinkId) -> Option<GroupId> {
        self.owners.get(&link).copied()
    }

    /// This member.
    pub fn own(&self) -> &Member {
        &self.own
    }

    /// Whether the host has an interface up, where the adapter declares it.
    pub fn interfaces(&self) -> Option<bool> {
        self.interfaces
    }

    /// The round-trip time and the class of path recorded for a link (001 FR-003).
    pub fn measures(&self, link: LinkId) -> Option<(Option<u64>, Option<crate::contract::PathClass>)> {
        let group = self.owners.get(&link)?;
        self.groups.get(group)?.measures(link)
    }
}

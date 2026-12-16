//! A member's groups over one adapter (`specs/001-links` FR-013).
//!
//! The adapter reports links, not groups: a link this member dialed belongs to the group that
//! asked for the dial; a link a peer dialed waits, unowned, for the peer's hello, which names its
//! group — another group's closes the link. From then on each link belongs to one group, carries
//! only its messages, and every action a group asks for passes through here on its way out.

use std::collections::BTreeMap;

use crate::contract::{
    Action, Address, Capabilities, CloseReason, GroupId, LinkEvent, LinkId, Member, MemberKey, StartError, TimerKind,
};
use crate::core::links::{HELLO_DEADLINE, MAX_LINKS};
use crate::core::{Config, ConfigError, Counts, Ctx, Group, JoinError, MAX_CONTACTS, Views};
use crate::random::Random;
use crate::wire::{self, Cause, MAX_MESSAGE, Message};

/// What the router takes in, besides the application's calls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// Something the adapter reported.
    Link(LinkEvent),
    /// A timer that fired.
    Timer(TimerKind),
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
    groups: BTreeMap<GroupId, Group>,
    owners: BTreeMap<LinkId, GroupId>,
    lobby: BTreeMap<LinkId, Waiting>,
    dials: Vec<(Address, GroupId)>,
    interfaces: Option<bool>,
    actions: Vec<Action>,
}

impl Router {
    /// A router for this member, `own`, over an adapter that declared `capabilities` — refused
    /// when a required capability is missing, naming each (001 FR-002).
    pub fn new(own: Member, capabilities: Capabilities) -> Result<Router, StartError> {
        capabilities.check()?;
        Ok(Router {
            own,
            capabilities,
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

    /// Runs one call into a group's core, then tracks the actions it asked for.
    fn run(&mut self, now: u64, random: &mut dyn Random, group: GroupId, call: impl FnOnce(&mut Group, &mut Ctx<'_>)) {
        let from = self.actions.len();
        let Some(core) = self.groups.get_mut(&group) else {
            return;
        };
        let mut cx = Ctx { now, random, capabilities: self.capabilities, out: &mut self.actions };
        call(core, &mut cx);
        self.track(group, from);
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
            Ok((Message::Hello { group, .. }, _)) if self.groups.contains_key(&group) => {
                self.owners.insert(link, group);
                self.run(now, random, group, |core, cx| {
                    core.opened(cx, link, waiting.peer, waiting.address, false);
                    core.message(cx, link, &bytes);
                });
            }
            Ok((Message::Hello { group, .. }, _)) => self.turn_away(link, CloseReason::OtherGroup { theirs: group }),
            Ok((message, _)) => {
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
                Some(group) => self.run(now, random, group, |core, cx| core.message(cx, link, &bytes)),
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
            TimerKind::Redial(group) | TimerKind::Contacts(group) => Some(group),
        };
        if let Some(group) = group {
            self.run(now, random, group, |core, cx| core.timer(cx, what));
        }
    }

    /// Joins a group, validating its configuration whole first (002 FR-010), and starts joining
    /// through its contacts.
    pub fn join(&mut self, now: u64, random: &mut dyn Random, config: Config) -> Result<(), JoinError> {
        config.validate()?;
        if self.groups.contains_key(&config.group) {
            return Err(JoinError::AlreadyJoined { group: config.group });
        }
        self.groups.insert(config.group, Group::new(&self.own, &config));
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

    /// Takes in one input.
    pub fn handle(&mut self, now: u64, random: &mut dyn Random, input: Input) {
        match input {
            Input::Link(event) => self.link_event(now, random, event),
            Input::Timer(what) => self.timer(now, random, what),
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
        std::mem::take(&mut self.actions)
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

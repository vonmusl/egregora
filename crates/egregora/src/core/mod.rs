//! The core: one state machine per group, with no input or output (`specs/001-links` FR-001,
//! FR-013; research R3).
//!
//! A [`Router`] holds a member's groups and hands each link to the group its hello names; each
//! group's links, views and messages take link events, timers that fired and the time in, and give
//! messages to send, dials, closes, timers and events out, as [`Action`]s. The driver on tokio
//! (`crate::runtime`) and the simulated network (`crate::sim`) both run this same core.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::fmt;

use crate::contract::{Action, Address, Capabilities, CloseReason, GroupId, LinkId, Member, MemberKey, PathClass, TimerKind};
use crate::messages::{self, Judge, Limits, Messages, Name, Out, PublishError, Refusals, SendToError, Signer};
use crate::random::{self, Random};
use crate::views;

pub mod links;
mod router;

pub use router::{Input, Router};

#[cfg(test)]
mod tests;

use links::{Deadline, Hops, Links, Opening, Received};

/// The most contacts the application gives at once (`specs/002-views`, *Limits*).
pub const MAX_CONTACTS: usize = 64;

/// A group's configuration, validated whole before the group starts (`specs/002-views` FR-010).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The group's identifier.
    pub group: GroupId,
    /// The neighbours to hold: 2 to 16, 8 by default.
    pub active: u8,
    /// The members to keep in reserve: 4 to 256, 32 by default.
    pub reserve: u16,
    /// The members to join through, in order: at most 64.
    pub contacts: Vec<Member>,
    /// The member's credential, which travels with its messages for the judges to read: 1 to
    /// 16 KiB, or none (`specs/003-messages` FR-005).
    pub credential: Option<Vec<u8>>,
    /// The limits of the group's messages (`specs/003-messages`, *Limits*).
    pub messages: Limits,
}

impl Config {
    /// The defaults of `specs/002-views`, *Limits*, for a group, with no contact.
    pub fn new(group: GroupId) -> Config {
        Config { group, active: 8, reserve: 32, contacts: Vec::new(), credential: None, messages: Limits::default() }
    }

    /// Checks every option against its range, naming the first one outside it.
    pub fn validate(&self) -> Result<(), ConfigError> {
        let checks = [
            ("active", u64::from(self.active), (2..=16).contains(&self.active), "2 to 16"),
            ("reserve", u64::from(self.reserve), (4..=256).contains(&self.reserve), "4 to 256"),
            ("contacts", self.contacts.len() as u64, self.contacts.len() <= MAX_CONTACTS, "at most 64"),
        ];
        if let Some((option, value, _, range)) = checks.into_iter().find(|(_, _, within, _)| !within) {
            return Err(ConfigError { option, value, range });
        }
        if let Some(credential) = &self.credential {
            messages::check_credential(credential)?;
        }
        self.messages.validate()
    }
}

/// An option of a group's configuration outside its range.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the option {option} is {value}, outside its range of {range}")]
pub struct ConfigError {
    /// The option.
    pub option: &'static str,
    /// Its value; for a list, its length.
    pub value: u64,
    /// The range, as the specification writes it.
    pub range: &'static str,
}

/// Why joining, leaving or asking about a group failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum JoinError {
    /// The configuration is outside its ranges.
    #[error("join refused: {0}")]
    Config(#[from] ConfigError),
    /// The member already belongs to the group.
    #[error("join refused: this member already belongs to the group {group}")]
    AlreadyJoined {
        /// The group.
        group: GroupId,
    },
    /// The member does not belong to the group.
    #[error("this member does not belong to the group {group}")]
    NotJoined {
        /// The group.
        group: GroupId,
    },
    /// The host stopped.
    #[error("the host stopped")]
    Stopped,
}

/// A group's views at one instant: its neighbours and its reserve, each member with its key and its
/// address (`specs/002-views` FR-009).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Views {
    /// The neighbours.
    pub active: Vec<Member>,
    /// The reserve.
    pub reserve: Vec<Member>,
}

/// Why a member left a view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dropped {
    /// Its link closed, for this reason.
    Lost {
        /// The reason.
        reason: CloseReason,
    },
    /// This member dropped it to make room for another.
    MadeRoom,
    /// It dropped this member to make room.
    Disconnected,
    /// It left the group.
    Goodbye,
    /// It left the reserve to become a neighbour.
    Neighbour,
    /// The reserve was full, and it was drawn to make room for another.
    Replaced,
    /// Its dials failed the most times in a row the reserve allows.
    Failures {
        /// The limit.
        limit: u8,
    },
    /// Its address led to another key, or to none.
    OtherKey {
        /// The key the network layer proved there.
        found: Option<MemberKey>,
    },
}

impl fmt::Display for Dropped {
    /// Why, in words.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Dropped::Lost { reason } => write!(f, "its link closed: {reason}"),
            Dropped::MadeRoom => write!(f, "dropped to make room"),
            Dropped::Disconnected => write!(f, "it made room"),
            Dropped::Goodbye => write!(f, "it left the group"),
            Dropped::Neighbour => write!(f, "it became a neighbour"),
            Dropped::Replaced => write!(f, "the reserve was full"),
            Dropped::Failures { limit } => write!(f, "{limit} failed dials in a row"),
            Dropped::OtherKey { found: Some(key) } => write!(f, "its address leads to {key}"),
            Dropped::OtherKey { found: None } => write!(f, "its address leads to no proven key"),
        }
    }
}

/// What a group tells the application, as it happens (`specs/002-views` FR-009, FR-011;
/// `specs/001-links` FR-014).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupEvent {
    /// Both views whole: the first event of every subscription.
    Views(Views),
    /// A member became a neighbour.
    NeighbourTaken(Member),
    /// A neighbour was dropped.
    NeighbourDropped {
        /// The member.
        member: Member,
        /// Why.
        why: Dropped,
    },
    /// A member entered the reserve.
    ReserveTaken(Member),
    /// A member left the reserve.
    ReserveDropped {
        /// The member.
        member: Member,
        /// Why.
        why: Dropped,
    },
    /// Every contact was tried and none accepted; they are tried again after the back-off.
    NoContactAnswered {
        /// The contacts tried.
        contacts: usize,
        /// The back-off before the next try, in milliseconds.
        retry_in_ms: u64,
    },
    /// A link was closed for breaking the contract or the protocol.
    LinkRefused {
        /// The peer's key, when the link named one.
        peer: Option<MemberKey>,
        /// The peer's address, as the adapter wrote it.
        address: Address,
        /// Why.
        reason: CloseReason,
    },
    /// A step of the views failed.
    Failed(views::Error),
    /// A message a member published was applied (`specs/003-messages` FR-015).
    Message {
        /// The member that published it.
        origin: MemberKey,
        /// Its name.
        name: Name,
        /// Its content name, when it has one.
        content: Option<Arc<[u8]>>,
        /// Its body, shared by every subscriber.
        body: Arc<[u8]>,
    },
    /// A neighbour sent a body to this member alone (`specs/003-messages` FR-014).
    Direct {
        /// The neighbour, as the link proved it.
        from: MemberKey,
        /// The body.
        body: Arc<[u8]>,
    },
    /// A message was named and no announcer gave its body (`specs/003-messages` FR-011).
    Lost {
        /// The member that published it.
        origin: MemberKey,
        /// Its name, when it was announced by its name.
        name: Option<Name>,
        /// Its content name, when it was announced by its content name.
        content: Option<Arc<[u8]>>,
    },
}

/// What a group counted (`specs/001-links` FR-010).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    /// Messages dropped above a link's rate.
    pub dropped_messages: u64,
    /// Links closed because the group held the most it may.
    pub refused_links: u64,
    /// What the group's messages refused, by reason (`specs/003-messages` FR-016).
    pub messages: Refusals,
}

/// What one call into the core carries: the time, the randomness, the capabilities, and where the
/// actions go.
pub(crate) struct Ctx<'a> {
    /// The time, in monotonic milliseconds.
    pub(crate) now: u64,
    /// Every draw.
    pub(crate) random: &'a mut dyn Random,
    /// What the adapter declared.
    pub(crate) capabilities: Capabilities,
    /// The host's hop pairs, shared by its groups.
    pub(crate) hops: &'a mut Hops,
    /// The actions, in order.
    pub(crate) out: &'a mut Vec<Action>,
}

impl Ctx<'_> {
    /// Asks for an action.
    pub(crate) fn act(&mut self, action: Action) {
        self.out.push(action);
    }

    /// Tells the application something about a group.
    pub(crate) fn event(&mut self, group: GroupId, event: GroupEvent) {
        self.out.push(Action::Event { group, event });
    }

    /// Draws a position below `count`, which must be above zero.
    pub(crate) fn draw(&mut self, count: usize) -> usize {
        random::below(self.random, count as u64) as usize
    }
}

/// One group's state machine: its links, its views and its messages (001 FR-013).
pub(crate) struct Group {
    group: GroupId,
    links: Links,
    views: views::Views,
    messages: Messages,
    /// What the messages asked for during a call, carried out at its end.
    out: Vec<Out>,
    /// The instant the group's one timer of the messages is set for.
    armed: Option<u64>,
}

impl Group {
    /// A group this member, `own`, joins with `config`, validated already, in its `incarnation`,
    /// with the application's judge.
    pub(crate) fn new(own: &Member, config: &Config, incarnation: u64, judge: Box<dyn Judge>) -> Group {
        let credential = config.credential.as_deref();
        Group {
            group: config.group,
            links: Links::new(own.key, config.group, &config.messages),
            views: views::Views::new(own.clone(), config.group, usize::from(config.active), usize::from(config.reserve)),
            messages: Messages::new(config.group, own.key, incarnation, credential, config.messages, judge),
            out: Vec::new(),
            armed: None,
        }
    }

    /// Brings the trees' neighbours in step with the views': a neighbour dropped, or carried by
    /// another link, first has the waits that depended on its old link asked of others (003
    /// FR-011, FR-013).
    fn sync(&mut self, cx: &mut Ctx<'_>) {
        let views: BTreeMap<MemberKey, LinkId> = self.views.neighbours().collect();
        for (peer, link) in self.messages.neighbours() {
            if views.get(&peer) != Some(&link) {
                self.messages.uncarried(link, cx.now, &mut self.out);
                if !views.contains_key(&peer) {
                    self.messages.left(peer);
                }
            }
        }
        for (peer, link) in views {
            self.messages.taken(peer, link);
        }
    }

    /// Carries out what the messages asked for: messages and names to the neighbours' links, events
    /// to the application.
    fn carry(&mut self, cx: &mut Ctx<'_>) {
        for out in core::mem::take(&mut self.out) {
            match out {
                Out::Send { to, message } => {
                    if let Some(link) = self.messages.link(to) {
                        self.links.send(cx, link, &message);
                    }
                }
                Out::Name { to, announcement } => {
                    if let Some(link) = self.messages.link(to) {
                        self.links.name(link, announcement);
                    }
                }
                Out::Event(event) => cx.event(self.group, event),
            }
        }
    }

    /// Ends every call into the group: the links closed as stuck reach the views, the trees follow
    /// the views, the waits stalled for a neighbour's room are asked when it has some, what the
    /// messages asked for is carried out, the names are framed, and the one timer is set for the
    /// earliest deadline when it moved earlier.
    pub(crate) fn after(&mut self, cx: &mut Ctx<'_>) {
        loop {
            let stuck = self.links.take_stuck();
            for (link, peer, reason) in &stuck {
                self.views.closed(&mut self.links, cx, *link, *peer, reason.clone());
            }
            self.sync(cx);
            self.messages.unstall(cx.now, &mut self.out);
            if stuck.is_empty() && self.out.is_empty() {
                break;
            }
            self.carry(cx);
        }
        self.links.frame(cx);
        if let Some(at) = self.messages.wake()
            && self.armed.is_none_or(|armed| at < armed)
        {
            self.armed = Some(at);
            cx.act(Action::Timer { at, what: TimerKind::Spread(self.group) });
        }
    }

    /// A link opened for this group.
    pub(crate) fn opened(&mut self, cx: &mut Ctx<'_>, link: LinkId, peer: Option<MemberKey>, address: Address, dialed: bool) {
        match self.links.open(cx, link, peer, address.clone(), dialed) {
            Opening::Refused => {
                if dialed {
                    self.views.opened(&mut self.links, cx, link, &address, peer, false);
                }
            }
            Opening::Kept { replaced } => {
                if let Some((old, old_peer)) = replaced {
                    self.views.closed(&mut self.links, cx, old, old_peer, CloseReason::Duplicate);
                }
                if dialed {
                    self.views.opened(&mut self.links, cx, link, &address, peer, true);
                }
            }
        }
    }

    /// A message arrived on one of the group's links: the views' go to the views, the rest to the
    /// messages, after the trees heard the peer's incarnation.
    pub(crate) fn message(&mut self, cx: &mut Ctx<'_>, link: LinkId, bytes: &[u8]) {
        match self.links.receive(cx, link, bytes) {
            Received::Ignored => {}
            Received::Closed { peer, reason } => self.views.closed(&mut self.links, cx, link, peer, reason),
            Received::Agreed => self.views.agreed(&mut self.links, cx),
            Received::Message { peer, message, incarnation } => {
                self.messages.born(peer, incarnation);
                if message.kind().of_the_views() {
                    self.views.message(&mut self.links, cx, link, peer, message);
                } else {
                    self.messages.received(peer, message, cx.now, &mut self.out);
                }
            }
        }
    }

    /// The adapter reported one of the group's links closed.
    pub(crate) fn closed(&mut self, cx: &mut Ctx<'_>, link: LinkId, reason: CloseReason) {
        if let Some(peer) = self.links.closed(cx, link) {
            self.views.closed(&mut self.links, cx, link, peer, reason);
        }
    }

    /// The network layer refused messages on a link for being full, and gave them back.
    pub(crate) fn full(&mut self, cx: &mut Ctx<'_>, link: LinkId, messages: Vec<Vec<u8>>) {
        self.links.full(cx, link, messages);
    }

    /// A full link can take more.
    pub(crate) fn ready(&mut self, cx: &mut Ctx<'_>, link: LinkId) {
        self.links.ready(cx, link);
    }

    /// A dial of the group's failed.
    pub(crate) fn dial_failed(&mut self, cx: &mut Ctx<'_>, address: &Address, cause: String) {
        self.views.dial_failed(&mut self.links, cx, address, cause);
    }

    /// A timer of the group's fired. At the hello's deadline, a link still awaiting the hello
    /// closes, and so does an agreed link that carries no neighbour and no step (002 FR-008).
    pub(crate) fn timer(&mut self, cx: &mut Ctx<'_>, what: TimerKind) {
        match what {
            TimerKind::Hello(link) => match self.links.deadline(cx, link) {
                Deadline::Gone => {}
                Deadline::Closed { peer, reason } => self.views.closed(&mut self.links, cx, link, peer, reason),
                Deadline::Agreed { peer } => {
                    if !self.views.busy(peer) {
                        self.links.close(cx, link, CloseReason::Unneeded);
                        self.views.closed(&mut self.links, cx, link, peer, CloseReason::Unneeded);
                    }
                }
            },
            TimerKind::Answer(link) => self.views.answer_deadline(&mut self.links, cx, link),
            TimerKind::Redial(_) => self.views.redial(&mut self.links, cx),
            TimerKind::Contacts(_) => self.views.retry_contacts(&mut self.links, cx),
            TimerKind::Spread(_) => {
                if self.armed.is_some_and(|armed| cx.now >= armed) {
                    self.armed = None;
                }
                self.messages.due(cx.now, &mut self.out);
            }
        }
    }

    /// The adapter gave a link's round-trip time.
    pub(crate) fn rtt(&mut self, link: LinkId, ms: u64) {
        self.links.rtt(link, ms);
        self.messages.measured(link, ms);
    }

    /// The adapter gave a link's class of path.
    pub(crate) fn path(&mut self, link: LinkId, class: PathClass) {
        self.links.path(link, class);
        self.messages.classed(link, class);
    }

    /// The application gave contacts.
    pub(crate) fn contacts(&mut self, cx: &mut Ctx<'_>, members: Vec<Member>) {
        self.views.contacts(&mut self.links, cx, members);
    }

    /// The application publishes a body to the group (003 FR-001).
    pub(crate) fn publish<S: Signer + ?Sized>(
        &mut self,
        cx: &mut Ctx<'_>,
        signer: &S,
        body: Vec<u8>,
        content: Option<Vec<u8>>,
    ) -> Result<Name, PublishError> {
        self.messages.publish(signer, body, content, cx.now, &mut self.out)
    }

    /// The application sends a body to one neighbour (003 FR-014).
    pub(crate) fn send(&mut self, to: MemberKey, body: Vec<u8>) -> Result<(), SendToError> {
        self.messages.send(to, body, &mut self.out)
    }

    /// The application changes the member's credential (003 FR-005).
    pub(crate) fn credential(&mut self, credential: Option<Vec<u8>>) -> Result<(), ConfigError> {
        self.messages.set_credential(credential)
    }

    /// The application's judge changed: every origin is judged again (003 FR-004).
    pub(crate) fn judge_again(&mut self, cx: &mut Ctx<'_>) {
        self.messages.judge_again(cx.now, &mut self.out);
    }

    /// The member leaves the group: a goodbye to each neighbour, and every link closed.
    pub(crate) fn leave(&mut self, cx: &mut Ctx<'_>) {
        self.views.leave(&mut self.links, cx);
    }

    /// The views, whole.
    pub(crate) fn views(&self) -> Views {
        self.views.snapshot()
    }

    /// What the group counted: the links', and the messages' refusals beside what the lanes dropped.
    pub(crate) fn counts(&self) -> Counts {
        let mut counts = self.links.counts();
        let lanes = counts.messages;
        let refused = self.messages.refusals();
        counts.messages = Refusals { names_dropped: lanes.names_dropped, bodies_named: lanes.bodies_named, ..refused };
        counts
    }

    /// The round-trip time and path class recorded for a link.
    pub(crate) fn measures(&self, link: LinkId) -> Option<(Option<u64>, Option<PathClass>)> {
        self.links.measures(link)
    }
}

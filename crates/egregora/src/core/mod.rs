//! The core: one state machine per group, with no input or output (`specs/001-links` FR-001,
//! FR-013; research R3).
//!
//! A [`Router`] holds a member's groups and hands each link to the group its hello names; each
//! group's links and views take link events, timers that fired and the time in, and give messages
//! to send, dials, closes, timers and events out, as [`Action`]s. The driver on tokio
//! (`crate::runtime`) and the simulated network (`crate::sim`) both run this same core.

use std::fmt;

use crate::contract::{Action, Address, Capabilities, CloseReason, GroupId, LinkId, Member, MemberKey, PathClass, TimerKind};
use crate::random::{self, Random};
use crate::views;

pub mod links;
mod router;

pub use router::{Input, Router};

use links::{Deadline, Links, Opening, Received};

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
}

impl Config {
    /// The defaults of `specs/002-views`, *Limits*, for a group, with no contact.
    pub fn new(group: GroupId) -> Config {
        Config { group, active: 8, reserve: 32, contacts: Vec::new() }
    }

    /// Checks every option against its range, naming the first one outside it.
    pub fn validate(&self) -> Result<(), ConfigError> {
        let checks = [
            ("active", u64::from(self.active), (2..=16).contains(&self.active), "2 to 16"),
            ("reserve", u64::from(self.reserve), (4..=256).contains(&self.reserve), "4 to 256"),
            ("contacts", self.contacts.len() as u64, self.contacts.len() <= MAX_CONTACTS, "at most 64"),
        ];
        match checks.into_iter().find(|(_, _, within, _)| !within) {
            Some((option, value, _, range)) => Err(ConfigError { option, value, range }),
            None => Ok(()),
        }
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
}

/// What a group counted (`specs/001-links` FR-010).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    /// Messages dropped above a link's rate.
    pub dropped_messages: u64,
    /// Links closed because the group held the most it may.
    pub refused_links: u64,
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

/// One group's state machine: its links and its views (001 FR-013).
pub(crate) struct Group {
    links: Links,
    views: views::Views,
}

impl Group {
    /// A group this member, `own`, joins with `config`, validated already.
    pub(crate) fn new(own: &Member, config: &Config) -> Group {
        Group {
            links: Links::new(own.key, config.group),
            views: views::Views::new(own.clone(), config.group, usize::from(config.active), usize::from(config.reserve)),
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

    /// A message arrived on one of the group's links.
    pub(crate) fn message(&mut self, cx: &mut Ctx<'_>, link: LinkId, bytes: &[u8]) {
        match self.links.receive(cx, link, bytes) {
            Received::Ignored => {}
            Received::Closed { peer, reason } => self.views.closed(&mut self.links, cx, link, peer, reason),
            Received::Agreed => self.views.agreed(&mut self.links, cx),
            Received::Message { peer, message } => self.views.message(&mut self.links, cx, link, peer, message),
        }
    }

    /// The adapter reported one of the group's links closed.
    pub(crate) fn closed(&mut self, cx: &mut Ctx<'_>, link: LinkId, reason: CloseReason) {
        if let Some(peer) = self.links.closed(link) {
            self.views.closed(&mut self.links, cx, link, peer, reason);
        }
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
        }
    }

    /// The adapter gave a link's round-trip time.
    pub(crate) fn rtt(&mut self, link: LinkId, ms: u64) {
        self.links.rtt(link, ms);
    }

    /// The adapter gave a link's class of path.
    pub(crate) fn path(&mut self, link: LinkId, class: PathClass) {
        self.links.path(link, class);
    }

    /// The application gave contacts.
    pub(crate) fn contacts(&mut self, cx: &mut Ctx<'_>, members: Vec<Member>) {
        self.views.contacts(&mut self.links, cx, members);
    }

    /// The member leaves the group: a goodbye to each neighbour, and every link closed.
    pub(crate) fn leave(&mut self, cx: &mut Ctx<'_>) {
        self.views.leave(&mut self.links, cx);
    }

    /// The views, whole.
    pub(crate) fn views(&self) -> Views {
        self.views.snapshot()
    }

    /// What the group counted.
    pub(crate) fn counts(&self) -> Counts {
        self.links.counts()
    }

    /// The round-trip time and path class recorded for a link.
    pub(crate) fn measures(&self, link: LinkId) -> Option<(Option<u64>, Option<PathClass>)> {
        self.links.measures(link)
    }
}

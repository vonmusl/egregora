//! The links of one group (`specs/001-links` FR-002, FR-007 to FR-010).
//!
//! Per link: its peer, who dialed it, the version its hellos agreed, and a token bucket. A link
//! goes `opened → awaiting hello → open → gone`: the hello is sent first each way, and anything
//! before the peer's hello, another group, no version in common or no hello within its deadline
//! closes it. One link per member; at most [`MAX_LINKS`] per group; every message bounded in size
//! before it is decoded, and in rate by the time it brings (research R8, R12).

use std::collections::BTreeMap;

use crate::contract::{Action, Address, CloseReason, GroupId, LinkId, MemberKey, PathClass, TimerKind};
use crate::core::{Counts, Ctx, GroupEvent};
use crate::wire::{self, Cause, MAX_MESSAGE, Message, VERSIONS};

/// The most links a group holds at once (`specs/001-links`, *Limits*).
pub const MAX_LINKS: usize = 64;

/// The hello's deadline, in milliseconds (`specs/001-links`, *Limits*).
pub const HELLO_DEADLINE: u64 = 5_000;

/// The burst a link may send, in messages (`specs/001-links`, *Limits*).
const BURST: u64 = 64;

/// One message's worth of the bucket, in thousandths, so that a refill of 64 messages a second is
/// a whole 64 thousandths a millisecond.
const TOKEN: u64 = 1_000;

/// The messages a link may send per second (`specs/001-links`, *Limits*): its refill, in
/// thousandths of a message per millisecond.
const PER_MILLISECOND: u64 = 64;

/// One link of the group.
struct Link {
    /// The peer's proven key.
    peer: MemberKey,
    /// Where the peer is reached, as the adapter wrote it.
    address: Address,
    /// Whether this member dialed it.
    dialed: bool,
    /// The version the hellos agreed; none while the peer's hello is awaited.
    version: Option<u64>,
    /// The bucket, in thousandths of a message.
    tokens: u64,
    /// The instant the bucket was last refilled.
    refilled: u64,
    /// The round-trip time, from the adapter or measured.
    rtt: Option<u64>,
    /// The class of the path, where the adapter gives it.
    path: Option<PathClass>,
}

/// What became of a link that opened.
pub(crate) enum Opening {
    /// It was closed, for the reason sent with the close.
    Refused,
    /// It was kept; it replaced the member's older link when one is named.
    Kept {
        /// The link it replaced, and its peer.
        replaced: Option<(LinkId, MemberKey)>,
    },
}

/// What a message received on a link came to.
pub(crate) enum Received {
    /// Nothing: an unknown link, or a message dropped above the rate.
    Ignored,
    /// The link was closed for it.
    Closed {
        /// The peer.
        peer: MemberKey,
        /// Why.
        reason: CloseReason,
    },
    /// The peer's hello agreed a version.
    Agreed,
    /// A message of the views.
    Message {
        /// The peer.
        peer: MemberKey,
        /// The message.
        message: Message,
    },
}

/// What a link's hello deadline found.
pub(crate) enum Deadline {
    /// The link is gone.
    Gone,
    /// No hello came: the link was closed.
    Closed {
        /// The peer.
        peer: MemberKey,
        /// Why.
        reason: CloseReason,
    },
    /// The hellos agreed in time.
    Agreed {
        /// The peer.
        peer: MemberKey,
    },
}

/// The links of one group.
pub(crate) struct Links {
    own: MemberKey,
    group: GroupId,
    links: BTreeMap<LinkId, Link>,
    by_peer: BTreeMap<MemberKey, LinkId>,
    counts: Counts,
}

/// Refills a link's bucket from the time a message brings, and takes one message's worth from
/// it: no timer refills it (research R8).
fn admit(link: &mut Link, now: u64) -> bool {
    let refill = now.saturating_sub(link.refilled).saturating_mul(PER_MILLISECOND);
    link.tokens = link.tokens.saturating_add(refill).min(BURST * TOKEN);
    link.refilled = link.refilled.max(now);
    if link.tokens < TOKEN {
        return false;
    }
    link.tokens -= TOKEN;
    true
}

impl Links {
    /// The links of a group this member, `own`, belongs to.
    pub(crate) fn new(own: MemberKey, group: GroupId) -> Links {
        Links { own, group, links: BTreeMap::new(), by_peer: BTreeMap::new(), counts: Counts::default() }
    }

    /// Adds a link: the one place the table grows.
    fn insert(&mut self, id: LinkId, link: Link) {
        self.by_peer.insert(link.peer, id);
        self.links.insert(id, link);
    }

    /// Removes a link: the one place the table shrinks.
    fn remove(&mut self, id: LinkId) -> Option<Link> {
        let link = self.links.remove(&id)?;
        if self.by_peer.get(&link.peer) == Some(&id) {
            self.by_peer.remove(&link.peer);
        }
        Some(link)
    }

    /// Asks for a link to be closed, and forgets it.
    fn shut(&mut self, cx: &mut Ctx<'_>, id: LinkId, reason: CloseReason) -> Option<Link> {
        cx.act(Action::Close { link: id, reason });
        self.remove(id)
    }

    /// Closes a link the contract refuses, and tells the application whose it was and why
    /// (001 FR-014).
    fn reject(&mut self, cx: &mut Ctx<'_>, id: LinkId, peer: Option<MemberKey>, address: Address, reason: CloseReason) {
        self.shut(cx, id, reason.clone());
        cx.event(self.group, GroupEvent::LinkRefused { peer, address, reason });
    }

    /// Closes an open link for a broken rule, giving back its peer.
    fn break_off(&mut self, cx: &mut Ctx<'_>, id: LinkId, reason: CloseReason) -> Received {
        let Some(link) = self.links.get(&id) else {
            return Received::Ignored;
        };
        let (peer, address) = (link.peer, link.address.clone());
        self.reject(cx, id, Some(peer), address, reason.clone());
        Received::Closed { peer, reason }
    }

    /// Whether a new link to `peer`, `dialed` or not, replaces the `existing` one: the link the
    /// greater key dialed stays, and when one member dialed both, the newer, for a member dials
    /// no one it already reaches (001 FR-007).
    fn keeps_new(&self, existing: &Link, peer: MemberKey, dialed: bool) -> bool {
        let dialer = |by_this_member: bool| if by_this_member { self.own } else { peer };
        let (old, new) = (dialer(existing.dialed), dialer(dialed));
        old == new || new > old
    }

    /// Agrees the hello the peer sent on a link, or closes the link for another group or no
    /// version in common (001 FR-008).
    fn hello(&mut self, cx: &mut Ctx<'_>, id: LinkId, group: GroupId, versions: Vec<u64>) -> Received {
        if group != self.group {
            return self.break_off(cx, id, CloseReason::OtherGroup { theirs: group });
        }
        let Some(agreed) = versions.iter().rev().find(|version| VERSIONS.contains(version)).copied() else {
            return self.break_off(cx, id, CloseReason::NoCommonVersion { ours: VERSIONS.to_vec(), theirs: versions });
        };
        let Some(link) = self.links.get_mut(&id) else {
            return Received::Ignored;
        };
        link.version = Some(agreed);
        Received::Agreed
    }

    /// Takes a link that opened, or closes it: one without its peer's key, one to this member
    /// itself, one over the group's limit, and the loser of two links to one member (001 FR-002,
    /// FR-007, FR-010). A kept link is sent the hello and given the hello's deadline.
    pub(crate) fn open(
        &mut self,
        cx: &mut Ctx<'_>,
        id: LinkId,
        peer: Option<MemberKey>,
        address: Address,
        dialed: bool,
    ) -> Opening {
        let Some(peer) = peer else {
            self.reject(cx, id, None, address, CloseReason::NoPeerKey);
            return Opening::Refused;
        };
        if peer == self.own {
            self.reject(cx, id, Some(peer), address, CloseReason::OwnKey);
            return Opening::Refused;
        }
        if self.links.len() >= MAX_LINKS {
            self.counts.refused_links += 1;
            self.reject(cx, id, Some(peer), address, CloseReason::TooManyLinks { limit: MAX_LINKS });
            return Opening::Refused;
        }
        let mut replaced = None;
        if let Some(existing) = self.by_peer.get(&peer).copied() {
            let keeps_new = self.links.get(&existing).is_some_and(|old| self.keeps_new(old, peer, dialed));
            if !keeps_new {
                self.reject(cx, id, Some(peer), address, CloseReason::Duplicate);
                return Opening::Refused;
            }
            let old_address = self.links.get(&existing).map(|old| old.address.clone()).unwrap_or_else(|| address.clone());
            self.reject(cx, existing, Some(peer), old_address, CloseReason::Duplicate);
            replaced = Some((existing, peer));
        }
        let link = Link {
            peer,
            address,
            dialed,
            version: None,
            tokens: BURST * TOKEN,
            refilled: cx.now,
            rtt: None,
            path: None,
        };
        self.insert(id, link);
        let hello = Message::Hello { group: self.group, versions: VERSIONS.to_vec() };
        cx.act(Action::Send { link: id, bytes: wire::encode(&hello, 0) });
        cx.act(Action::Timer { at: cx.now + HELLO_DEADLINE, what: TimerKind::Hello(id) });
        Opening::Kept { replaced }
    }

    /// Reads a message from a link: over the size bound it closes the link before a byte is decoded;
    /// above the rate it is dropped and counted; broken bytes, or anything but a hello first, close
    /// the link, naming the type (001 FR-008 to FR-010).
    pub(crate) fn receive(&mut self, cx: &mut Ctx<'_>, id: LinkId, bytes: &[u8]) -> Received {
        if !self.links.contains_key(&id) {
            return Received::Ignored;
        }
        if bytes.len() > MAX_MESSAGE {
            return self.break_off(cx, id, CloseReason::TooLarge { size: bytes.len(), limit: MAX_MESSAGE });
        }
        let Some(link) = self.links.get_mut(&id) else {
            return Received::Ignored;
        };
        if !admit(link, cx.now) {
            self.counts.dropped_messages += 1;
            return Received::Ignored;
        }
        let (peer, agreed) = (link.peer, link.version);
        let (message, version) = match wire::decode(bytes) {
            Ok(decoded) => decoded,
            Err(error) => return self.break_off(cx, id, CloseReason::Malformed { error }),
        };
        let out_of_order = |kind| CloseReason::Malformed { error: wire::Error { kind, offset: 0, cause: Cause::OutOfOrder } };
        match (message, agreed) {
            (Message::Hello { group, versions }, None) => self.hello(cx, id, group, versions),
            (message, None) | (message @ Message::Hello { .. }, Some(_)) => {
                self.break_off(cx, id, out_of_order(message.kind()))
            }
            (message, Some(agreed)) if version != Some(agreed) => {
                let cause = Cause::Version { agreed, found: version.unwrap_or_default() };
                self.break_off(cx, id, CloseReason::Malformed { error: wire::Error { kind: message.kind(), offset: 0, cause } })
            }
            (message, Some(_)) => Received::Message { peer, message },
        }
    }

    /// Sends a message of the views on a link whose hellos agreed; on any other it sends nothing.
    pub(crate) fn send(&mut self, cx: &mut Ctx<'_>, id: LinkId, message: &Message) {
        if let Some(version) = self.links.get(&id).and_then(|link| link.version) {
            cx.act(Action::Send { link: id, bytes: wire::encode(message, version) });
        }
    }

    /// Closes a link for a step of the views, giving back its peer.
    pub(crate) fn close(&mut self, cx: &mut Ctx<'_>, id: LinkId, reason: CloseReason) -> Option<MemberKey> {
        self.shut(cx, id, reason).map(|link| link.peer)
    }

    /// Closes a link for a broken rule the views found, telling the application.
    pub(crate) fn refuse(&mut self, cx: &mut Ctx<'_>, id: LinkId, reason: CloseReason) -> Option<MemberKey> {
        match self.break_off(cx, id, reason) {
            Received::Closed { peer, .. } => Some(peer),
            _ => None,
        }
    }

    /// Forgets a link the adapter reported closed, giving back its peer.
    pub(crate) fn closed(&mut self, id: LinkId) -> Option<MemberKey> {
        self.remove(id).map(|link| link.peer)
    }

    /// The hello's deadline of a link: one still awaiting the peer's hello closes (001 FR-008).
    pub(crate) fn deadline(&mut self, cx: &mut Ctx<'_>, id: LinkId) -> Deadline {
        let Some(link) = self.links.get(&id) else {
            return Deadline::Gone;
        };
        if link.version.is_some() {
            return Deadline::Agreed { peer: link.peer };
        }
        match self.break_off(cx, id, CloseReason::HelloDeadline { limit_ms: HELLO_DEADLINE }) {
            Received::Closed { peer, reason } => Deadline::Closed { peer, reason },
            _ => Deadline::Gone,
        }
    }

    /// The link to `peer` whose hellos agreed, if any.
    pub(crate) fn agreed(&self, peer: MemberKey) -> Option<LinkId> {
        let id = *self.by_peer.get(&peer)?;
        self.links.get(&id)?.version.map(|_| id)
    }

    /// Whether any link reaches `peer`, agreed or not.
    pub(crate) fn reaches(&self, peer: MemberKey) -> bool {
        self.by_peer.contains_key(&peer)
    }

    /// The peer of a link.
    pub(crate) fn peer(&self, id: LinkId) -> Option<MemberKey> {
        self.links.get(&id).map(|link| link.peer)
    }

    /// The address of a link's peer, as the adapter wrote it.
    pub(crate) fn address(&self, id: LinkId) -> Option<Address> {
        self.links.get(&id).map(|link| link.address.clone())
    }

    /// Every link, in order.
    pub(crate) fn ids(&self) -> Vec<LinkId> {
        self.links.keys().copied().collect()
    }

    /// Records a link's round-trip time, from the adapter or measured from a request to its answer
    /// (001 FR-003).
    pub(crate) fn rtt(&mut self, id: LinkId, ms: u64) {
        if let Some(link) = self.links.get_mut(&id) {
            link.rtt = Some(ms);
        }
    }

    /// Records the class of a link's path, for the steps that use it (001 FR-003).
    pub(crate) fn path(&mut self, id: LinkId, class: PathClass) {
        if let Some(link) = self.links.get_mut(&id) {
            link.path = Some(class);
        }
    }

    /// The round-trip time and path class of a link, as recorded.
    pub(crate) fn measures(&self, id: LinkId) -> Option<(Option<u64>, Option<PathClass>)> {
        self.links.get(&id).map(|link| (link.rtt, link.path))
    }

    /// The messages dropped above the rate and the links refused over the limit.
    pub(crate) fn counts(&self) -> Counts {
        self.counts
    }
}

#[cfg(test)]
mod tests;

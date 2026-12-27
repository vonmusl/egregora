//! The links of one group (`specs/001-links` FR-002, FR-007 to FR-010, FR-015, FR-016).
//!
//! Per link: its peer, who dialed it, the version its hellos agreed, a token bucket, the last hop
//! pair it carried, and its lane. A link goes `opened → awaiting hello → open → gone`: the hello is
//! sent first each way, and anything before the peer's hello, another group, no version in common
//! or no hello within its deadline closes it. One link per member; at most [`MAX_LINKS`] per group;
//! every message bounded in size before it is decoded, the views' in rate by the time they bring
//! (research R8, R12 of 001), and every one after the hello in order by its hop pair (research R7
//! of 003). A link the network layer refused a message on for being full keeps what waits for it in
//! its lane, bounded, until it can take more (research R12 of 003).

use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::vec::Vec;

use crate::contract::{Action, Address, CloseReason, GroupId, LinkId, MemberKey, PathClass, TimerKind};
use crate::core::{Counts, Ctx, GroupEvent};
use crate::messages::Limits;
use crate::messages::tree::announcement;
use crate::wire::{self, Announcement, Cause, FRAME_BYTES, FRAME_NAMES, Hop, MAX_MESSAGE, Message, VERSIONS, WINDOW};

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

/// The messages that wait for a full link (`specs/001-links`, *Limits*).
pub const LANE: usize = 256;

/// The bytes that wait for a full link (`specs/001-links`, *Limits*).
pub const LANE_BYTES: usize = 256 * 1024;

/// The members whose greatest incarnation a host keeps (`specs/001-links`, *Limits*).
pub const MEMBERS: usize = 8192;

/// The bytes a frame of names takes beside its names, at most: its type, version, hop pair and the
/// head of its list.
const FRAME_HEAD: usize = 32;

/// What a host knows of the hop pairs: its own, and the greatest incarnation heard from each
/// member (`specs/001-links` FR-015). One per host, shared by its groups.
pub(crate) struct Hops {
    /// The member's incarnation, and the count of the last message it sent.
    own: Hop,
    /// Each member heard: its greatest incarnation, when it was last heard, and its open links.
    members: BTreeMap<MemberKey, Heard>,
    /// The members with no open link, by when they were last heard: the first forgotten.
    quiet: BTreeSet<(u64, MemberKey)>,
}

/// What a host knows of one member's hop pairs.
struct Heard {
    /// The greatest incarnation heard.
    incarnation: u64,
    /// When it was last heard.
    at: u64,
    /// Its open links, in every group.
    links: u32,
}

impl Hops {
    /// A host's hop pairs, in the member's `incarnation`: no message sent, no member heard.
    pub(crate) fn new(incarnation: u64) -> Hops {
        Hops { own: Hop { incarnation, count: 0 }, members: BTreeMap::new(), quiet: BTreeSet::new() }
    }

    /// The member's incarnation.
    pub(crate) fn incarnation(&self) -> u64 {
        self.own.incarnation
    }

    /// The pair of the next message the host sends, on any link: the count grows by one.
    fn next(&mut self) -> Hop {
        self.own.count = self.own.count.saturating_add(1);
        self.own
    }

    /// A link to a member opened: the member is kept while any link to it is open; a new one
    /// past the bound forgets the member heard from longest ago with no open link.
    fn linked(&mut self, peer: MemberKey, now: u64) {
        if !self.members.contains_key(&peer) && self.members.len() >= MEMBERS
            && let Some((_, quiet)) = self.quiet.pop_first()
        {
            self.members.remove(&quiet);
        }
        let heard = self.members.entry(peer).or_insert(Heard { incarnation: 0, at: now, links: 0 });
        self.quiet.remove(&(heard.at, peer));
        heard.links += 1;
    }

    /// A link to a member closed.
    fn unlinked(&mut self, peer: MemberKey) {
        if let Some(heard) = self.members.get_mut(&peer) {
            heard.links = heard.links.saturating_sub(1);
            if heard.links == 0 {
                self.quiet.insert((heard.at, peer));
            }
        }
    }

    /// The greatest incarnation heard from a member; 0 for one never heard.
    fn greatest(&self, peer: MemberKey) -> u64 {
        self.members.get(&peer).map_or(0, |heard| heard.incarnation)
    }

    /// A member was heard, on an open link, in `incarnation`.
    fn heard(&mut self, peer: MemberKey, incarnation: u64, now: u64) {
        if let Some(heard) = self.members.get_mut(&peer) {
            heard.incarnation = heard.incarnation.max(incarnation);
            heard.at = now;
        }
    }
}

/// What waits for one link.
#[derive(Default)]
struct Lane {
    /// The network layer refused a message for being full, and has not said it takes more since.
    full: bool,
    /// The messages waiting, encoded, in order, each with its name when it is a body.
    waiting: VecDeque<(Vec<u8>, Option<Announcement>)>,
    /// Their bytes.
    bytes: usize,
    /// The names waiting to be framed, oldest first.
    names: VecDeque<Announcement>,
    /// Their bytes.
    name_bytes: usize,
}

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
    /// The last hop pair the link carried.
    hop: Option<Hop>,
    /// What waits for it.
    lane: Lane,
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
    /// A message after the hellos.
    Message {
        /// The peer.
        peer: MemberKey,
        /// The message.
        message: Message,
        /// The peer's incarnation, from the message's hop pair.
        incarnation: u64,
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
    /// The names that may wait for one link, and their bytes, from the group's limits.
    names: (usize, usize),
    /// The links closed as stuck during a call, for the group to tell the views after it.
    stuck: Vec<(LinkId, MemberKey, CloseReason)>,
}

/// The range `back` and `next` make together, when `next` continues or overlaps `back`'s range of
/// the same origin's incarnation, from its first sequence on, and the two fit the window.
fn joined(back: &Announcement, next: &Announcement) -> Option<Announcement> {
    let (Announcement::Range { origin, incarnation, first, last }, Announcement::Range { origin: o, incarnation: i, first: f, last: l }) =
        (back, next)
    else {
        return None;
    };
    let end = (*last).max(*l);
    let within = origin == o && incarnation == i && f >= first && *f <= last.saturating_add(1) && end - first < WINDOW;
    within.then_some(Announcement::Range { origin: *origin, incarnation: *incarnation, first: *first, last: end })
}

/// Merges a frame's names, sorted: consecutive or overlapping sequences of one origin's incarnation
/// become one range, no longer than the window, and a name given twice is given once.
fn merge(names: Vec<Announcement>) -> Vec<Announcement> {
    let mut merged: Vec<Announcement> = Vec::with_capacity(names.len());
    for name in names {
        if let Some(back) = merged.last_mut() {
            if let Some(range) = joined(back, &name) {
                *back = range;
                continue;
            }
            if *back == name {
                continue;
            }
        }
        merged.push(name);
    }
    merged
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
    /// The links of a group this member, `own`, belongs to, under the group's limits.
    pub(crate) fn new(own: MemberKey, group: GroupId, limits: &Limits) -> Links {
        Links {
            own,
            group,
            links: BTreeMap::new(),
            by_peer: BTreeMap::new(),
            counts: Counts::default(),
            names: (limits.names, limits.name_bytes),
            stuck: Vec::new(),
        }
    }

    /// Adds a link: the one place the table grows.
    fn insert(&mut self, cx: &mut Ctx<'_>, id: LinkId, link: Link) {
        cx.hops.linked(link.peer, cx.now);
        self.by_peer.insert(link.peer, id);
        self.links.insert(id, link);
    }

    /// Removes a link: the one place the table shrinks.
    fn remove(&mut self, cx: &mut Ctx<'_>, id: LinkId) -> Option<Link> {
        let link = self.links.remove(&id)?;
        cx.hops.unlinked(link.peer);
        if self.by_peer.get(&link.peer) == Some(&id) {
            self.by_peer.remove(&link.peer);
        }
        Some(link)
    }

    /// Asks for a link to be closed, and forgets it.
    fn shut(&mut self, cx: &mut Ctx<'_>, id: LinkId, reason: CloseReason) -> Option<Link> {
        cx.act(Action::Close { link: id, reason });
        self.remove(cx, id)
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
            hop: None,
            lane: Lane::default(),
        };
        self.insert(cx, id, link);
        let hello = Message::Hello { group: self.group, versions: VERSIONS.to_vec() };
        cx.act(Action::Send { link: id, bytes: wire::encode(&hello, 0, Hop::default()) });
        cx.act(Action::Timer { at: cx.now + HELLO_DEADLINE, what: TimerKind::Hello(id) });
        Opening::Kept { replaced }
    }

    /// Checks a message's hop pair against the last the link carried and the greatest incarnation
    /// heard from its peer on any link, keeping it when it follows them (001 FR-015): `Err` gives
    /// the pair it had to follow.
    fn hop(link: &mut Link, hops: &mut Hops, hop: Hop, now: u64) -> Result<(), Hop> {
        let greatest = hops.greatest(link.peer);
        let after = link.hop.unwrap_or(Hop { incarnation: greatest, count: 0 });
        let behind = match link.hop {
            Some(last) => hop.incarnation < last.incarnation || (hop.incarnation == last.incarnation && hop.count <= last.count),
            None => false,
        };
        if behind || hop.incarnation < greatest {
            return Err(after);
        }
        link.hop = Some(hop);
        hops.heard(link.peer, hop.incarnation, now);
        Ok(())
    }

    /// Reads a message from a link: over the size bound it closes the link before a byte is decoded;
    /// broken bytes, anything but a hello first, another version than the one agreed, or a hop pair
    /// that does not follow the link's last close the link, naming the type; a message of the views
    /// above the rate is dropped and counted (001 FR-008 to FR-010, FR-015).
    pub(crate) fn receive(&mut self, cx: &mut Ctx<'_>, id: LinkId, bytes: &[u8]) -> Received {
        if !self.links.contains_key(&id) {
            return Received::Ignored;
        }
        if bytes.len() > MAX_MESSAGE {
            return self.break_off(cx, id, CloseReason::TooLarge { size: bytes.len(), limit: MAX_MESSAGE });
        }
        let decoded = match wire::decode(bytes) {
            Ok(decoded) => decoded,
            Err(error) => return self.break_off(cx, id, CloseReason::Malformed { error }),
        };
        let Some(link) = self.links.get_mut(&id) else {
            return Received::Ignored;
        };
        let (peer, agreed) = (link.peer, link.version);
        let malformed = |kind, cause| CloseReason::Malformed { error: wire::Error { kind, offset: 0, cause } };
        let (message, version) = (decoded.message, decoded.version);
        let kind = message.kind();
        match (message, agreed) {
            (Message::Hello { group, versions }, None) => self.hello(cx, id, group, versions),
            (_, None) | (Message::Hello { .. }, Some(_)) => self.break_off(cx, id, malformed(kind, Cause::OutOfOrder)),
            (_, Some(agreed)) if version != Some(agreed) => {
                let cause = Cause::Version { agreed, found: version.unwrap_or_default() };
                self.break_off(cx, id, malformed(kind, cause))
            }
            (message, Some(_)) => {
                let hop = decoded.hop.unwrap_or_default();
                if let Err(after) = Links::hop(link, cx.hops, hop, cx.now) {
                    return self.break_off(cx, id, malformed(kind, Cause::Hop { found: hop, after }));
                }
                if kind.of_the_views() && !admit(link, cx.now) {
                    self.counts.dropped_messages += 1;
                    return Received::Ignored;
                }
                Received::Message { peer, message, incarnation: hop.incarnation }
            }
        }
    }

    /// Queues a name for a link's next frame — merged into the last one when it continues its range
    /// —, dropping and counting the oldest past the lane's bound (003 FR-009).
    pub(crate) fn name(&mut self, id: LinkId, name: Announcement) {
        let Links { links, counts, names: (limit, limit_bytes), .. } = self;
        let Some(link) = links.get_mut(&id) else {
            return;
        };
        let lane = &mut link.lane;
        if let Some(back) = lane.names.back_mut()
            && let Some(range) = joined(back, &name)
        {
            lane.name_bytes = lane.name_bytes - back.encoded_len() + range.encoded_len();
            *back = range;
            return;
        }
        lane.name_bytes += name.encoded_len();
        lane.names.push_back(name);
        while lane.names.len() > *limit || lane.name_bytes > *limit_bytes {
            let Some(oldest) = lane.names.pop_front() else {
                break;
            };
            lane.name_bytes -= oldest.encoded_len();
            counts.messages.names_dropped += 1;
        }
    }

    /// Keeps a message for a full link, in order: one past the lane's bound goes as its name when it
    /// is a body, and closes the link as stuck otherwise (001 FR-016).
    fn wait(&mut self, cx: &mut Ctx<'_>, id: LinkId, bytes: Vec<u8>, name: Option<Announcement>) {
        let Some(link) = self.links.get_mut(&id) else {
            return;
        };
        let lane = &mut link.lane;
        if lane.waiting.len() < LANE && lane.bytes + bytes.len() <= LANE_BYTES {
            lane.bytes += bytes.len();
            lane.waiting.push_back((bytes, name));
            return;
        }
        if let Some(name) = name {
            self.counts.messages.bodies_named += 1;
            return self.name(id, name);
        }
        let reason = CloseReason::Stuck { waiting: lane.waiting.len(), bytes: lane.bytes, limit_messages: LANE, limit_bytes: LANE_BYTES };
        let peer = link.peer;
        self.shut(cx, id, reason.clone());
        self.stuck.push((id, peer, reason));
    }

    /// Sends a message on a link whose hellos agreed, under the host's next hop pair — or keeps it
    /// in the link's lane while the link is full —; on any other link it sends nothing.
    pub(crate) fn send(&mut self, cx: &mut Ctx<'_>, id: LinkId, message: &Message) {
        let Some(link) = self.links.get(&id) else {
            return;
        };
        let Some(version) = link.version else {
            return;
        };
        let bytes = wire::encode(message, version, cx.hops.next());
        if !link.lane.full {
            return cx.act(Action::Send { link: id, bytes });
        }
        let name = match message {
            Message::Signed(signed) => Some(announcement(signed)),
            _ => None,
        };
        self.wait(cx, id, bytes, name);
    }

    /// The network layer refused messages on a link for being full, and gave them back in the order
    /// they were sent: they wait first, before what waited already, until it takes more (001
    /// FR-016).
    pub(crate) fn full(&mut self, cx: &mut Ctx<'_>, id: LinkId, messages: Vec<Vec<u8>>) {
        let Some(link) = self.links.get_mut(&id) else {
            return;
        };
        link.lane.full = true;
        link.lane.bytes = 0;
        let waited = core::mem::take(&mut link.lane.waiting);
        for bytes in messages {
            let name = match wire::decode(&bytes) {
                Ok(wire::Decoded { message: Message::Signed(signed), .. }) => Some(announcement(&signed)),
                _ => None,
            };
            self.wait(cx, id, bytes, name);
        }
        for (bytes, name) in waited {
            self.wait(cx, id, bytes, name);
        }
    }

    /// A full link can take more: what waits for it goes, in order (001 FR-016).
    pub(crate) fn ready(&mut self, cx: &mut Ctx<'_>, id: LinkId) {
        let Some(link) = self.links.get_mut(&id) else {
            return;
        };
        link.lane.full = false;
        link.lane.bytes = 0;
        for (bytes, _) in core::mem::take(&mut link.lane.waiting) {
            cx.act(Action::Send { link: id, bytes });
        }
    }

    /// Frames the names waiting for each link that can take them: sorted, merged into ranges, at
    /// most the names and bytes of one frame each (003 FR-009). Called once at the end of each turn
    /// of the core, so that what arrived at once goes in one frame, with no timer.
    pub(crate) fn frame(&mut self, cx: &mut Ctx<'_>) {
        for (id, link) in &mut self.links {
            let Some(version) = link.version.filter(|_| !link.lane.full && !link.lane.names.is_empty()) else {
                continue;
            };
            let mut names: Vec<Announcement> = link.lane.names.drain(..).collect();
            link.lane.name_bytes = 0;
            names.sort();
            let mut frame = Vec::new();
            let mut bytes = FRAME_HEAD;
            for name in merge(names) {
                let size = name.encoded_len();
                if frame.len() == FRAME_NAMES || bytes + size > FRAME_BYTES {
                    let message = Message::Names(core::mem::take(&mut frame));
                    let encoded = wire::encode(&message, version, cx.hops.next());
                    cx.act(Action::Send { link: *id, bytes: encoded });
                    bytes = FRAME_HEAD;
                }
                bytes += size;
                frame.push(name);
            }
            if !frame.is_empty() {
                let encoded = wire::encode(&Message::Names(frame), version, cx.hops.next());
                cx.act(Action::Send { link: *id, bytes: encoded });
            }
        }
    }

    /// The links closed as stuck since the last call.
    pub(crate) fn take_stuck(&mut self) -> Vec<(LinkId, MemberKey, CloseReason)> {
        core::mem::take(&mut self.stuck)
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
    pub(crate) fn closed(&mut self, cx: &mut Ctx<'_>, id: LinkId) -> Option<MemberKey> {
        self.remove(cx, id).map(|link| link.peer)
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

    /// The messages dropped above the rate, the links refused over the limit, and what the lanes
    /// dropped.
    pub(crate) fn counts(&self) -> Counts {
        self.counts
    }
}

#[cfg(test)]
mod tests;

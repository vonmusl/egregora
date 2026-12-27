//! The tree of each origin, the waits for bodies, and the bodies kept (`specs/003-messages` FR-007
//! to FR-013; research R9 to R11, R13).
//!
//! A pure state machine, one per group, tested alone as the views are: it takes what happened — a
//! neighbour taken or dropped, a link's facts, a message applied, a frame of names, a request — and
//! gives back what to send, in [`Action`]s. Each origin has its own tree ([LIT-PLUMTREE], one tree per
//! source): a mask of the neighbours its bodies are pushed to eagerly, the others hearing names; the
//! parent that last pushed a new body; at most one trial. A wait is repaired by the event that dooms
//! it — the parent's link closing, no eager neighbour left, an answer that the body is gone — and its
//! safety deadline is the one timer, for when no event comes.

use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use super::limits::Limits;
use crate::contract::{LinkId, MemberKey, PathClass};
use crate::wire::{Announcement, Content, Selector, Signed};

/// The most neighbours a group's trees hold: the active view's largest size.
pub(crate) const NEIGHBOURS: usize = 16;

/// The bytes a body kept is charged beside its body and content name: its name, signature and
/// the bookkeeping that finds it.
const KEPT_OVERHEAD: usize = 160;

/// What the tree asks the group to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    /// Send a message applied to a neighbour.
    Body {
        /// The neighbour.
        to: MemberKey,
        /// The message, as its origin signed it.
        message: Arc<Signed>,
    },
    /// Queue a name in a neighbour's lane, framed with the others when the lane is handed over.
    Name {
        /// The neighbour.
        to: MemberKey,
        /// What it names.
        announcement: Announcement,
    },
    /// Ask a neighbour for a body.
    Want {
        /// The neighbour.
        to: MemberKey,
        /// The origin whose tree it is asked in.
        origin: MemberKey,
        /// What is asked.
        selector: Selector,
        /// Whether the link should push that origin's bodies from now on.
        graft: bool,
    },
    /// Tell a neighbour its link no longer pushes an origin's bodies here.
    Prune {
        /// The neighbour.
        to: MemberKey,
        /// The origin.
        origin: MemberKey,
    },
    /// Tell a neighbour a body it asked for is no longer kept.
    Gone {
        /// The neighbour.
        to: MemberKey,
        /// The origin.
        origin: MemberKey,
        /// What it asked.
        selector: Selector,
    },
    /// No announcer is left to ask for a body: the application hears it is lost.
    Lost {
        /// The origin.
        origin: MemberKey,
        /// What was waited for.
        selector: Selector,
    },
    /// Something past a bound was refused, and is counted.
    Refused(Refusal),
}

/// What the tree refuses, each counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// A frame of names that would open more waits, or hold more bytes of names, than the bounds:
    /// refused whole, before any name in it was looked at.
    Waits,
    /// An origin with no room for its tree: every tree held a body or a wait.
    Trees,
}

/// The selector a message is named by in its origin's tree: its content name when it has one, its
/// name otherwise (research R13).
pub(crate) fn selector_of(message: &Signed) -> Selector {
    match &message.content {
        Some(content) => Selector::Content(content.clone()),
        None => Selector::Name { incarnation: message.incarnation, sequence: message.sequence },
    }
}

/// The announcement of one selector of an origin's tree.
fn announcement_of(origin: MemberKey, selector: &Selector) -> Announcement {
    match selector {
        Selector::Name { incarnation, sequence } => {
            Announcement::Range { origin, incarnation: *incarnation, first: *sequence, last: *sequence }
        }
        Selector::Content(content) => Announcement::Content { origin, content: content.clone() },
    }
}

/// The name a message is announced by: its content name, or its sequence as a range of one.
pub(crate) fn announcement(message: &Signed) -> Announcement {
    announcement_of(message.origin, &selector_of(message))
}

/// The bytes a body kept is charged.
fn kept_size(message: &Signed) -> usize {
    message.body.len() + message.content.as_ref().map_or(0, |content| content.as_bytes().len()) + KEPT_OVERHEAD
}

/// The bit of a neighbour slot in a mask.
fn bit(slot: u8) -> u16 {
    1 << slot
}

/// One neighbour of the group, and what its link's events said of it.
#[derive(Debug, Clone)]
struct Neighbour {
    /// Its bit in each origin's mask, freed when it leaves.
    slot: u8,
    /// The link that carries it.
    link: LinkId,
    /// False once that link closed, until the neighbour leaves.
    up: bool,
    /// The class of the link's path; a link whose class is not given is direct.
    class: PathClass,
    /// The link's round-trip time, in milliseconds, when measured.
    rtt: Option<u64>,
    /// The greatest incarnation it showed; 0 before the first.
    incarnation: u64,
    /// The requests for bodies in flight to it, bounded by the asks of [`Limits`].
    asks: usize,
    /// The waits it would be asked first, held until its requests in flight leave room, in order;
    /// a wait that moved on since is passed over.
    stalled: VecDeque<Pending>,
}

/// A body kept to answer a request for it.
struct Kept {
    /// The message, as its origin signed it.
    message: Arc<Signed>,
    /// The bytes it is charged.
    size: usize,
    /// When it was kept.
    at: u64,
}

/// A neighbour that named a body waited for; each is asked at most once each time it names it.
#[derive(Debug, Clone, Copy)]
struct Announcer {
    /// The neighbour.
    peer: MemberKey,
    /// Whether it was asked since it last named the body.
    asked: bool,
    /// How often it was asked; one asked less often goes first.
    asks: u8,
}

/// A body waited for.
struct Missing {
    /// The neighbours that named it, in arrival order, bounded; the cheapest not asked is next.
    announcers: Vec<Announcer>,
    /// Its safety deadline, mirrored in the ordered index of deadlines.
    due: u64,
    /// The neighbour asked, once a request went out.
    asked: Option<MemberKey>,
    /// The link the wait depends on — the parent's while its eager copy is awaited, the asked
    /// neighbour's after a request —, whose closing repairs the wait at once.
    carrier: Option<LinkId>,
    /// The announcement that opened it, whose bytes are charged until its last wait ends.
    announcement: Arc<Announcement>,
    /// The neighbour whose room for a request it waits for, its deadline disarmed meanwhile: every
    /// announcer it could ask had as many requests in flight as the limit.
    stalled: Option<MemberKey>,
}

/// What asking for a body did.
enum Ask {
    /// A request went out.
    Want(Action),
    /// Every announcer that could be asked had no room for one more request: the wait waits for one.
    Stalled,
    /// No announcer is left to ask.
    Nobody,
}

/// An origin's one trial: a link grafted by a request, confirmed only by the body it sends.
#[derive(Debug, Clone)]
struct Trial {
    /// The neighbour grafted provisionally.
    candidate: MemberKey,
    /// The body that confirms it.
    selector: Selector,
}

/// One origin's tree.
struct Source {
    /// The eager neighbours' bits; the others are lazy for this origin.
    eager: u16,
    /// When the tree was made, which orders the forgetting of idle trees.
    order: u64,
    /// The bodies kept and the waits of this origin, which keep its tree from being forgotten.
    held: usize,
    /// The eager neighbour that last pushed a new body of this origin.
    parent: Option<MemberKey>,
    /// At most one trial at a time; the parent keeps pushing until it is confirmed.
    trial: Option<Trial>,
}

/// The bytes and waits of one announcement, charged once whatever the count of its waits.
struct Charge {
    /// The announcement's bytes.
    bytes: usize,
    /// Its waits still open.
    held: usize,
}

/// A wait's key: the origin, and the selector in its tree.
type Pending = (MemberKey, Selector);

/// The trees of a group's origins, their waits and the bodies kept: all bounded by the group's
/// [`Limits`].
pub(crate) struct Tree {
    /// The group's limits.
    limits: Limits,
    /// The neighbours, each with its slot.
    neighbours: BTreeMap<MemberKey, Neighbour>,
    /// Each origin's tree.
    origins: BTreeMap<MemberKey, Source>,
    /// The trees that hold no body and no wait, oldest first: the ones that may be forgotten.
    idle: BTreeSet<(u64, MemberKey)>,
    /// The count of trees ever made, which orders them.
    made: u64,
    /// The bodies kept, by origin and selector.
    kept: BTreeMap<Pending, Kept>,
    /// The bodies kept, oldest first.
    order: VecDeque<Pending>,
    /// The bytes of the bodies kept.
    bytes: usize,
    /// The waits.
    missing: BTreeMap<Pending, Missing>,
    /// Every wait's deadline, in order, so that expiring them never scans the waits.
    deadlines: BTreeSet<(u64, Pending)>,
    /// For each content name waited for, the origins whose trees wait for it.
    waiting: BTreeMap<Content, BTreeSet<MemberKey>>,
    /// The charge of each announcement with waits open.
    charges: BTreeMap<Announcement, Charge>,
    /// The bytes of announcements charged.
    missing_bytes: usize,
    /// Prunes owed by trials cancelled where no action could be returned.
    owed: Vec<Action>,
    /// The neighbours whose requests in flight went down since stalled waits were last asked.
    freed: BTreeSet<MemberKey>,
}

impl Tree {
    /// No neighbour and no tree yet, under a group's limits.
    pub(crate) fn new(limits: Limits) -> Tree {
        Tree {
            limits,
            neighbours: BTreeMap::new(),
            origins: BTreeMap::new(),
            idle: BTreeSet::new(),
            made: 0,
            kept: BTreeMap::new(),
            order: VecDeque::new(),
            bytes: 0,
            missing: BTreeMap::new(),
            deadlines: BTreeSet::new(),
            waiting: BTreeMap::new(),
            charges: BTreeMap::new(),
            missing_bytes: 0,
            owed: Vec::new(),
            freed: BTreeSet::new(),
        }
    }

    /// The mask of every slot a neighbour holds.
    fn active(&self) -> u16 {
        self.neighbours.values().fold(0, |mask, neighbour| mask | bit(neighbour.slot))
    }

    /// Makes an origin's tree, every neighbour eager in it, forgetting the oldest idle tree when
    /// the bound is reached; refuses when every tree holds a body or a wait.
    fn ensure(&mut self, origin: MemberKey) -> Result<(), Refusal> {
        if self.origins.contains_key(&origin) {
            return Ok(());
        }
        let order = self.made.checked_add(1).ok_or(Refusal::Trees)?;
        while self.origins.len() >= self.limits.origins {
            let (_, oldest) = self.idle.pop_first().ok_or(Refusal::Trees)?;
            self.origins.remove(&oldest);
        }
        let eager = self.active();
        self.origins.insert(origin, Source { eager, order, held: 0, parent: None, trial: None });
        self.idle.insert((order, origin));
        self.made = order;
        Ok(())
    }

    /// Makes a neighbour's edge in an origin's tree eager or lazy; a member that is no neighbour is
    /// never grafted.
    fn edge(&mut self, peer: MemberKey, origin: MemberKey, eager: bool) {
        let Some(neighbour) = self.neighbours.get(&peer) else {
            return;
        };
        if let Some(source) = self.origins.get_mut(&origin) {
            if eager {
                source.eager |= bit(neighbour.slot);
            } else {
                source.eager &= !bit(neighbour.slot);
            }
        }
    }

    /// Whether a neighbour is eager in an origin's tree.
    fn eager(&self, peer: MemberKey, origin: MemberKey) -> bool {
        let Some(neighbour) = self.neighbours.get(&peer) else {
            return false;
        };
        self.origins.get(&origin).is_some_and(|source| source.eager & bit(neighbour.slot) != 0)
    }

    /// Keeps an origin's tree from being forgotten, for one more body kept or wait.
    fn pin(&mut self, origin: MemberKey) {
        if let Some(source) = self.origins.get_mut(&origin) {
            self.idle.remove(&(source.order, origin));
            source.held += 1;
        }
    }

    /// Releases one pin; a tree with none left may be forgotten again.
    fn unpin(&mut self, origin: MemberKey) {
        if let Some(source) = self.origins.get_mut(&origin) {
            source.held -= 1;
            if source.held == 0 {
                self.idle.insert((source.order, origin));
            }
        }
    }

    /// Takes back a wait's request in flight, if it has one: the neighbour asked has room for one more,
    /// and its stalled waits are asked at the next [`Tree::unstall`].
    fn release(&mut self, key: &Pending) {
        let Some(peer) = self.missing.get_mut(key).and_then(|missing| missing.asked.take()) else {
            return;
        };
        if let Some(neighbour) = self.neighbours.get_mut(&peer) {
            neighbour.asks = neighbour.asks.saturating_sub(1);
            self.freed.insert(peer);
        }
    }

    /// Ends one wait, releasing its deadline, its share of its announcement's charge and its pin;
    /// whether there was one.
    fn forget(&mut self, key: &Pending) -> bool {
        self.release(key);
        let Some(missing) = self.missing.remove(key) else {
            return false;
        };
        self.deadlines.remove(&(missing.due, key.clone()));
        if let Some(charge) = self.charges.get_mut(&*missing.announcement) {
            charge.held -= 1;
            if charge.held == 0 {
                self.missing_bytes -= charge.bytes;
                self.charges.remove(&*missing.announcement);
            }
        }
        if let Selector::Content(content) = &key.1
            && let Some(roots) = self.waiting.get_mut(content)
        {
            roots.remove(&key.0);
            if roots.is_empty() {
                self.waiting.remove(content);
            }
        }
        self.unpin(key.0);
        true
    }

    /// The neighbours known to hold a body: each that named it, in any tree that waits for it.
    /// What a neighbour holds is known from the waits alone: a body is passed on once, when applied.
    fn holders(&self, origin: MemberKey, selector: &Selector) -> BTreeSet<MemberKey> {
        let peers = |root: MemberKey| {
            let missing = self.missing.get(&(root, selector.clone()));
            missing.into_iter().flat_map(|missing| missing.announcers.iter().map(|announcer| announcer.peer))
        };
        match selector {
            Selector::Name { .. } => peers(origin).collect(),
            Selector::Content(content) => {
                let roots = self.waiting.get(content).into_iter().flatten();
                roots.flat_map(|root| peers(*root)).collect()
            }
        }
    }

    /// Ends every wait a body settles — its own, and for a content name every origin's wait for that
    /// content —, giving the origins whose wait it was.
    fn settle(&mut self, origin: MemberKey, selector: &Selector) -> BTreeSet<MemberKey> {
        let roots = match selector {
            Selector::Name { .. } => BTreeSet::from([origin]),
            Selector::Content(content) => self.waiting.remove(content).unwrap_or_default(),
        };
        roots.into_iter().filter(|root| self.forget(&(*root, selector.clone()))).collect()
    }

    /// Drops the oldest bodies kept while over the bounds, and every one kept past its time.
    fn trim(&mut self, now: u64) {
        while let Some(key) = self.order.front() {
            let over = self.order.len() > self.limits.kept || self.bytes > self.limits.kept_bytes;
            let old = self.kept.get(key).is_none_or(|kept| now.saturating_sub(kept.at) >= self.limits.keep_ms);
            if !over && !old {
                break;
            }
            let Some(key) = self.order.pop_front() else {
                break;
            };
            if let Some(kept) = self.kept.remove(&key) {
                self.bytes -= kept.size;
                self.unpin(key.0);
            }
        }
    }

    /// Keeps a body to answer requests; whether it is kept, within the bounds.
    fn keep(&mut self, key: Pending, message: Arc<Signed>, now: u64) -> bool {
        let size = kept_size(&message);
        if size > self.limits.kept_bytes {
            return false;
        }
        if self.kept.contains_key(&key) {
            return true;
        }
        self.pin(key.0);
        self.kept.insert(key.clone(), Kept { message, size, at: now });
        self.order.push_back(key.clone());
        self.bytes += size;
        self.trim(now);
        self.kept.contains_key(&key)
    }

    /// The candidate of an origin's trial, when the trial waits for exactly that selector.
    fn trial_for(&self, origin: MemberKey, selector: &Selector) -> Option<MemberKey> {
        let trial = self.origins.get(&origin)?.trial.as_ref()?;
        (trial.selector == *selector).then_some(trial.candidate)
    }

    /// Takes an origin's trial.
    fn take_trial(&mut self, origin: MemberKey) -> Option<Trial> {
        self.origins.get_mut(&origin)?.trial.take()
    }

    /// Cancels an origin's trial: its edge goes lazy again and, with `prune`, the candidate is told.
    fn cancel(&mut self, origin: MemberKey, prune: bool) -> Option<Action> {
        let trial = self.take_trial(origin)?;
        self.edge(trial.candidate, origin, false);
        let told = prune && self.neighbours.contains_key(&trial.candidate);
        told.then_some(Action::Prune { to: trial.candidate, origin })
    }

    /// Whether a request to `peer` becomes the origin's one trial, grafting its edge
    /// provisionally: never to the parent, never beside another trial, only to a neighbour.
    fn graft(&mut self, origin: MemberKey, peer: MemberKey, selector: &Selector) -> bool {
        let Some(source) = self.origins.get(&origin) else {
            return false;
        };
        if source.parent == Some(peer) || source.trial.is_some() || !self.neighbours.contains_key(&peer) {
            return false;
        }
        if let Some(source) = self.origins.get_mut(&origin) {
            source.trial = Some(Trial { candidate: peer, selector: selector.clone() });
        }
        self.edge(peer, origin, true);
        true
    }

    /// Whether a body of `size` bytes goes eagerly on a path of `class` (research R10).
    fn eager_for(&self, class: PathClass, size: usize) -> bool {
        match class {
            PathClass::Direct => size < self.limits.eager_direct,
            PathClass::Relayed => size < self.limits.eager_relayed,
        }
    }

    /// The safety deadline's delay after a request to a link of round-trip time `rtt`: that time
    /// times the factor, within the bounds; the greatest with none measured.
    fn safety(&self, rtt: Option<u64>) -> u64 {
        let Limits { safety_factor, safety_minimum_ms, safety_maximum_ms, .. } = self.limits;
        rtt.map_or(safety_maximum_ms, |rtt| rtt.saturating_mul(safety_factor)).clamp(safety_minimum_ms, safety_maximum_ms)
    }

    /// What ranks a neighbour as an announcer: a link known closed last, then a direct path before a
    /// relayed one, then a measured round-trip time before none, and the shorter first.
    fn cost(&self, peer: MemberKey) -> (bool, bool, bool, u64) {
        match self.neighbours.get(&peer) {
            Some(neighbour) => {
                let relayed = neighbour.class == PathClass::Relayed;
                (!neighbour.up, relayed, neighbour.rtt.is_none(), neighbour.rtt.unwrap_or(0))
            }
            None => (false, false, true, 0),
        }
    }

    /// Orders two announcers, cheapest first, the smaller key between equals.
    fn rank(&self, left: MemberKey, right: MemberKey) -> Ordering {
        self.cost(left).cmp(&self.cost(right)).then_with(|| left.cmp(&right))
    }

    /// The round-trip time of a neighbour's link, when measured.
    fn rtt(&self, peer: MemberKey) -> Option<u64> {
        self.neighbours.get(&peer).and_then(|neighbour| neighbour.rtt)
    }

    /// The link a wait on `peer` depends on, while it is open.
    fn carrier(&self, peer: MemberKey) -> Option<LinkId> {
        self.neighbours.get(&peer).filter(|neighbour| neighbour.up).map(|neighbour| neighbour.link)
    }

    /// Moves a wait's deadline, keeping the index exact.
    fn reschedule(&mut self, key: &Pending, due: u64) {
        if let Some(missing) = self.missing.get_mut(key) {
            self.deadlines.remove(&(missing.due, key.clone()));
            missing.due = due;
            self.deadlines.insert((due, key.clone()));
        }
    }

    /// Whether a neighbour has room for one more request in flight.
    fn room(&self, peer: MemberKey) -> bool {
        self.neighbours.get(&peer).is_some_and(|neighbour| neighbour.asks < self.limits.asks)
    }

    /// Holds a wait until `peer` has room for a request: its deadline is disarmed, since an event —
    /// a request to that neighbour ending — asks it.
    fn stall(&mut self, key: &Pending, peer: MemberKey) {
        let Some(missing) = self.missing.get_mut(key) else {
            return;
        };
        missing.carrier = None;
        self.deadlines.remove(&(missing.due, key.clone()));
        if missing.stalled == Some(peer) {
            return;
        }
        missing.stalled = Some(peer);
        if let Some(neighbour) = self.neighbours.get_mut(&peer) {
            neighbour.stalled.push_back(key.clone());
        }
    }

    /// Asks the cheapest announcer of a wait not asked since it named the body, with `live` passing
    /// over one whose link is known closed, and arms the deadline from that link's round-trip time;
    /// one asked less often goes first. When every such announcer has as many requests in flight as
    /// the limit, the wait is stalled on the cheapest. The request grafts only as the origin's one
    /// trial.
    fn ask(&mut self, key: &Pending, now: u64, live: bool) -> Ask {
        let Some(missing) = self.missing.get(key) else {
            return Ask::Nobody;
        };
        let order = |tree: &Tree, left: &Announcer, right: &Announcer| {
            left.asks.cmp(&right.asks).then_with(|| tree.rank(left.peer, right.peer))
        };
        let mut best: Option<Announcer> = None;
        let mut roomy: Option<Announcer> = None;
        for announcer in missing.announcers.iter().filter(|announcer| !announcer.asked) {
            if live && self.cost(announcer.peer).0 {
                continue;
            }
            if best.is_none_or(|best| order(self, announcer, &best) == Ordering::Less) {
                best = Some(*announcer);
            }
            if self.room(announcer.peer) && roomy.is_none_or(|roomy| order(self, announcer, &roomy) == Ordering::Less) {
                roomy = Some(*announcer);
            }
        }
        let Some(best) = best else {
            return Ask::Nobody;
        };
        self.release(key);
        let Some(Announcer { peer, .. }) = roomy else {
            self.stall(key, best.peer);
            return Ask::Stalled;
        };
        let carrier = self.carrier(peer);
        if let Some(missing) = self.missing.get_mut(key) {
            for announcer in missing.announcers.iter_mut().filter(|announcer| announcer.peer == peer) {
                announcer.asked = true;
                announcer.asks = announcer.asks.saturating_add(1);
            }
            missing.asked = Some(peer);
            missing.carrier = carrier;
            missing.stalled = None;
        }
        if let Some(neighbour) = self.neighbours.get_mut(&peer) {
            neighbour.asks += 1;
        }
        let delay = self.safety(self.rtt(peer));
        self.reschedule(key, now.saturating_add(delay));
        let graft = self.graft(key.0, peer, &key.1);
        Ask::Want(Action::Want { to: peer, origin: key.0, selector: key.1.clone(), graft })
    }

    /// Cancels the origin's trial when it waits for exactly this wait's body.
    fn cancel_named(&mut self, key: &Pending) -> Option<Action> {
        self.trial_for(key.0, &key.1)?;
        self.cancel(key.0, true)
    }

    /// Asks the next announcer of a wait whose request went unanswered — or whose asked neighbour
    /// answered it no longer keeps the body —, cancelling the trial that request made; with none left
    /// the body is lost.
    fn next(&mut self, key: &Pending, now: u64, live: bool) -> Vec<Action> {
        let mut actions = Vec::new();
        let Some(asked) = self.missing.get(key).map(|missing| missing.asked) else {
            return actions;
        };
        if asked.is_some() && self.trial_for(key.0, &key.1) == asked {
            actions.extend(self.cancel(key.0, true));
        }
        match self.ask(key, now, live) {
            Ask::Want(want) => actions.push(want),
            Ask::Stalled => {}
            Ask::Nobody => {
                self.forget(key);
                actions.extend(self.cancel_named(key));
                actions.push(Action::Lost { origin: key.0, selector: key.1.clone() });
            }
        }
        actions
    }

    /// Where the eager copy of a body named by `announcer` may still come from: `None` when it is
    /// known that none can — the parent named it, the parent's link closed, or no other eager
    /// neighbour's link is open —; otherwise the parent's link, when there is a parent.
    fn pushing(&self, origin: MemberKey, announcer: MemberKey) -> Option<Option<LinkId>> {
        let source = self.origins.get(&origin)?;
        if let Some(parent) = source.parent {
            if parent == announcer {
                return None;
            }
            if let Some(neighbour) = self.neighbours.get(&parent) {
                return neighbour.up.then_some(Some(neighbour.link));
            }
        }
        let mut others = self.neighbours.iter().filter(|(peer, _)| **peer != announcer);
        let other = others.any(|(_, neighbour)| source.eager & bit(neighbour.slot) != 0 && neighbour.up);
        other.then_some(None)
    }

    /// A neighbour taken: it gets a free slot, eager in every origin's tree; a neighbour already
    /// held is carried by `link` from now on.
    pub(crate) fn joined(&mut self, peer: MemberKey, link: LinkId) {
        if let Some(neighbour) = self.neighbours.get_mut(&peer) {
            neighbour.link = link;
            neighbour.up = true;
            return;
        }
        let active = self.active();
        let Some(slot) = (0..NEIGHBOURS as u8).find(|slot| active & bit(*slot) == 0) else {
            return;
        };
        let neighbour = Neighbour {
            slot,
            link,
            up: true,
            class: PathClass::Direct,
            rtt: None,
            incarnation: 0,
            asks: 0,
            stalled: VecDeque::new(),
        };
        self.neighbours.insert(peer, neighbour);
        for source in self.origins.values_mut() {
            source.eager |= bit(slot);
        }
    }

    /// A neighbour dropped: its slot is freed everywhere — it is no origin's parent or trial, and
    /// no wait's announcer, carrier or neighbour asked —, and the slot it held is given back. A wait
    /// still stalled on it is due at once.
    pub(crate) fn left(&mut self, peer: MemberKey) -> Option<u8> {
        let neighbour = self.neighbours.remove(&peer)?;
        for key in &neighbour.stalled {
            if self.missing.get(key).is_some_and(|missing| missing.stalled == Some(peer)) {
                if let Some(missing) = self.missing.get_mut(key) {
                    missing.stalled = None;
                }
                self.reschedule(key, 0);
            }
        }
        for source in self.origins.values_mut() {
            source.eager &= !bit(neighbour.slot);
            if source.parent == Some(peer) {
                source.parent = None;
            }
            if source.trial.as_ref().is_some_and(|trial| trial.candidate == peer) {
                source.trial = None;
            }
        }
        for missing in self.missing.values_mut() {
            missing.announcers.retain(|announcer| announcer.peer != peer);
            if missing.carrier == Some(neighbour.link) {
                missing.carrier = None;
            }
            if missing.asked == Some(peer) {
                missing.asked = None;
            }
        }
        self.freed.remove(&peer);
        Some(neighbour.slot)
    }

    /// A neighbour's link measured its round-trip time: it ranks announcers at their next use, and
    /// never asks for a body nor cuts a parent that delivers.
    pub(crate) fn measured(&mut self, peer: MemberKey, rtt: u64) {
        if let Some(neighbour) = self.neighbours.get_mut(&peer) {
            neighbour.rtt = Some(rtt);
        }
    }

    /// A neighbour's link changed the class of its path.
    pub(crate) fn classed(&mut self, peer: MemberKey, class: PathClass) {
        if let Some(neighbour) = self.neighbours.get_mut(&peer) {
            neighbour.class = class;
        }
    }

    /// A link closed: every wait that depended on it, or stalled on its neighbour, asks the
    /// cheapest other announcer whose link is open, at once, and a trial that went on it is
    /// cancelled; a stalled wait with no other announcer is due at once. Called before the
    /// neighbour it carried leaves.
    pub(crate) fn uncarried(&mut self, link: LinkId, now: u64) -> Vec<Action> {
        let mut peer = None;
        let mut stalled = VecDeque::new();
        for (key, neighbour) in &mut self.neighbours {
            if neighbour.link == link {
                neighbour.up = false;
                peer = Some(*key);
                stalled = core::mem::take(&mut neighbour.stalled);
            }
        }
        let affected: Vec<Pending> =
            self.missing.iter().filter(|(_, missing)| missing.carrier == Some(link)).map(|(key, _)| key.clone()).collect();
        let mut actions = Vec::new();
        for key in affected {
            if let Some(missing) = self.missing.get_mut(&key) {
                missing.carrier = None;
            }
            if peer.is_some() && self.trial_for(key.0, &key.1) == peer {
                actions.extend(self.cancel(key.0, true));
            }
            if let Ask::Want(want) = self.ask(&key, now, true) {
                actions.push(want);
            }
        }
        for key in stalled {
            let Some(missing) = self.missing.get_mut(&key) else {
                continue;
            };
            if missing.stalled != peer {
                continue;
            }
            missing.stalled = None;
            match self.ask(&key, now, true) {
                Ask::Want(want) => actions.push(want),
                Ask::Stalled => {}
                Ask::Nobody => self.reschedule(&key, now),
            }
        }
        actions
    }

    /// The next wait stalled on `peer`, taken off its stall, while the neighbour's link is up and it
    /// has room; a wait that moved on since it stalled there is passed over.
    fn unstalled(&mut self, peer: MemberKey) -> Option<Pending> {
        loop {
            let neighbour = self.neighbours.get_mut(&peer).filter(|neighbour| neighbour.up && neighbour.asks < self.limits.asks)?;
            let key = neighbour.stalled.pop_front()?;
            if let Some(missing) = self.missing.get_mut(&key).filter(|missing| missing.stalled == Some(peer)) {
                missing.stalled = None;
                return Some(key);
            }
        }
    }

    /// Asks the waits stalled on each neighbour whose requests in flight went down, in the order
    /// they stalled, while it has room (003 FR-011).
    pub(crate) fn unstall(&mut self, now: u64) -> Vec<Action> {
        let mut actions = Vec::new();
        while let Some(peer) = self.freed.pop_first() {
            while let Some(key) = self.unstalled(peer) {
                match self.ask(&key, now, true) {
                    Ask::Want(want) => actions.push(want),
                    Ask::Stalled => {}
                    Ask::Nobody => self.reschedule(&key, now),
                }
            }
        }
        actions
    }

    /// A neighbour showed the incarnation `incarnation` (research R7). A greater one ends the waits
    /// for its own older incarnations' messages, which the window refuses anyway; after a restart,
    /// whose process lost what it kept, it also cancels its trials, without a prune, and forgets that
    /// it was known to hold what it named before. A request it was asked runs on to its deadline.
    pub(crate) fn born(&mut self, peer: MemberKey, incarnation: u64) {
        let Some(neighbour) = self.neighbours.get_mut(&peer) else {
            return;
        };
        if incarnation <= neighbour.incarnation {
            return;
        }
        let restarted = neighbour.incarnation != 0;
        neighbour.incarnation = incarnation;
        let first = (peer, Selector::Name { incarnation: 0, sequence: 0 });
        let older: Vec<Pending> = self
            .missing
            .range(first..)
            .take_while(|(key, _)| key.0 == peer)
            .filter(|(key, _)| matches!(key.1, Selector::Name { incarnation: was, .. } if was < incarnation))
            .map(|(key, _)| key.clone())
            .collect();
        for key in older {
            self.forget(&key);
            if self.trial_for(key.0, &key.1).is_some() {
                self.cancel(key.0, false);
            }
        }
        if restarted {
            let trials: Vec<MemberKey> = self
                .origins
                .iter()
                .filter(|(_, source)| source.trial.as_ref().is_some_and(|trial| trial.candidate == peer))
                .map(|(origin, _)| *origin)
                .collect();
            for origin in trials {
                self.cancel(origin, false);
            }
            for missing in self.missing.values_mut() {
                missing.announcers.retain(|announcer| announcer.peer != peer);
            }
        }
    }

    /// A neighbour pruned its link from one origin's tree: that origin's alone.
    pub(crate) fn pruned(&mut self, peer: MemberKey, origin: MemberKey) {
        self.edge(peer, origin, false);
        if let Some(source) = self.origins.get_mut(&origin) {
            if source.parent == Some(peer) {
                source.parent = None;
            }
            if source.trial.as_ref().is_some_and(|trial| trial.candidate == peer) {
                source.trial = None;
            }
        }
    }

    /// A body checked and held, or refused, no longer waits; a trial that waited for it is
    /// cancelled, since only a body applied confirms one. Its prune is owed.
    pub(crate) fn settled(&mut self, origin: MemberKey, selector: &Selector) {
        let key = (origin, selector.clone());
        self.forget(&key);
        if let Some(prune) = self.cancel_named(&key) {
            self.owed.push(prune);
        }
    }

    /// A body proven by its signature that the tree will not carry — its origin refused by the
    /// judge, or its content applied already — ends every wait for it and any trial on it. The
    /// prunes are owed.
    pub(crate) fn unaccepted(&mut self, origin: MemberKey, selector: &Selector) {
        let mut roots = self.settle(origin, selector);
        roots.insert(origin);
        for root in roots {
            if self.trial_for(root, selector).is_some()
                && let Some(prune) = self.cancel(root, true)
            {
                self.owed.push(prune);
            }
        }
    }

    /// A copy that lost the race to another copy of the same body ends its wait only: the copy that
    /// won decided the trial.
    pub(crate) fn duplicate(&mut self, origin: MemberKey, selector: &Selector) {
        self.forget(&(origin, selector.clone()));
    }

    /// The prunes owed by trials cancelled where no action could be returned.
    pub(crate) fn owed(&mut self) -> Vec<Action> {
        core::mem::take(&mut self.owed)
    }

    /// A message applied — published by the member itself (`from` none) or received from a
    /// neighbour: it goes as a body to each eager neighbour that can take it eagerly and as a name
    /// to the others, never back to where it came from nor to a neighbour known to hold it. The
    /// neighbour it came from becomes the origin's parent when its edge was eager, or when it was the
    /// trial's candidate, which the body confirms.
    pub(crate) fn accepted(&mut self, from: Option<MemberKey>, message: Arc<Signed>, now: u64) -> Vec<Action> {
        let origin = message.origin;
        let selector = selector_of(&message);
        if let Err(refusal) = self.ensure(origin) {
            self.settle(origin, &selector);
            return vec![Action::Refused(refusal)];
        }
        let holders = self.holders(origin, &selector);
        let roots = self.settle(origin, &selector);
        let mut actions = Vec::new();
        let candidate = self.trial_for(origin, &selector);
        let confirmed = candidate.is_some() && candidate == from;
        if confirmed {
            self.take_trial(origin);
        } else if candidate.is_some() {
            actions.extend(self.cancel(origin, true));
        }
        for root in roots.into_iter().filter(|root| *root != origin) {
            if self.trial_for(root, &selector).is_some() {
                actions.extend(self.cancel(root, true));
            }
        }
        if let Some(peer) = from
            && (confirmed || self.eager(peer, origin))
            && let Some(source) = self.origins.get_mut(&origin)
        {
            source.parent = Some(peer);
        }
        let retained = self.keep((origin, selector.clone()), Arc::clone(&message), now);
        let Some(source) = self.origins.get(&origin) else {
            return actions;
        };
        let size = message.body.len();
        for (peer, neighbour) in &self.neighbours {
            if Some(*peer) == from || holders.contains(peer) || !neighbour.up {
                continue;
            }
            if source.eager & bit(neighbour.slot) != 0 && self.eager_for(neighbour.class, size) {
                actions.push(Action::Body { to: *peer, message: Arc::clone(&message) });
            } else if retained {
                actions.push(Action::Name { to: *peer, announcement: announcement_of(origin, &selector) });
            }
        }
        actions
    }

    /// A copy of a body came again from a neighbour: that origin's edge to it is pruned, and the
    /// neighbour told when the edge was eager; a parent that sent one is the parent no more.
    pub(crate) fn repeated(&mut self, from: MemberKey, origin: MemberKey) -> Vec<Action> {
        let eager = self.eager(from, origin);
        self.edge(from, origin, false);
        if let Some(source) = self.origins.get_mut(&origin)
            && source.parent == Some(from)
        {
            source.parent = None;
        }
        if eager { vec![Action::Prune { to: from, origin }] } else { Vec::new() }
    }

    /// A frame of names from a neighbour: refused whole when it could open more waits, or charge
    /// more bytes, than the bounds leave, before any name in it is looked at. A name of an origin
    /// the judge refused, of a message applied or of a body kept opens nothing. A new wait arms its
    /// deadline from the announcer's round-trip time, or asks at once when no eager neighbour can
    /// still push the body; a second announcer adds a candidate, asked at once by a wait stalled for
    /// room; an announcer that names the body again may be asked again.
    pub(crate) fn announced(
        &mut self,
        from: MemberKey,
        names: &[Announcement],
        known: impl Fn(MemberKey) -> bool,
        applied: impl Fn(MemberKey, &Selector) -> bool,
        now: u64,
    ) -> Vec<Action> {
        let positions: u64 = names.iter().map(Announcement::count).sum();
        let bytes: usize = names.iter().map(Announcement::encoded_len).sum();
        let free = self.limits.waits.saturating_sub(self.missing.len()) as u64;
        if positions > free || bytes > self.limits.wait_bytes.saturating_sub(self.missing_bytes) {
            return vec![Action::Refused(Refusal::Waits)];
        }
        let delay = self.safety(self.rtt(from));
        let mut actions = Vec::new();
        for announcement in names {
            let origin = announcement.origin();
            if !self.origins.contains_key(&origin) && !known(origin) {
                continue;
            }
            if let Err(refusal) = self.ensure(origin) {
                actions.push(Action::Refused(refusal));
                continue;
            }
            let pushing = self.pushing(origin, from);
            let shared = Arc::new(announcement.clone());
            let mut fresh = 0;
            for selector in announcement.selectors() {
                if applied(origin, &selector) {
                    continue;
                }
                let key = (origin, selector);
                if self.kept.contains_key(&key) {
                    continue;
                }
                if !self.missing.contains_key(&key) {
                    fresh += 1;
                    if let Selector::Content(content) = &key.1 {
                        self.waiting.entry(content.clone()).or_default().insert(origin);
                    }
                    self.pin(origin);
                    let due = now.saturating_add(delay);
                    let carrier = pushing.flatten();
                    let missing =
                        Missing { announcers: Vec::new(), due, asked: None, carrier, announcement: Arc::clone(&shared), stalled: None };
                    self.missing.insert(key.clone(), missing);
                    self.deadlines.insert((due, key.clone()));
                }
                let (unasked, stalled) = match self.missing.get_mut(&key) {
                    Some(missing) => {
                        let room = missing.announcers.len() < self.limits.announcers;
                        match missing.announcers.iter_mut().find(|announcer| announcer.peer == from) {
                            Some(announcer) => announcer.asked = false,
                            None if room => missing.announcers.push(Announcer { peer: from, asked: false, asks: 0 }),
                            None => {}
                        }
                        (missing.asked.is_none(), missing.stalled.is_some())
                    }
                    None => (false, false),
                };
                if unasked && (pushing.is_none() || stalled)
                    && let Ask::Want(want) = self.ask(&key, now, false)
                {
                    actions.push(want);
                }
            }
            if fresh > 0 {
                let charge = self.charges.entry(announcement.clone()).or_insert_with(|| {
                    let bytes = announcement.encoded_len();
                    self.missing_bytes += bytes;
                    Charge { bytes, held: 0 }
                });
                charge.held += fresh;
            }
        }
        actions
    }

    /// A neighbour asked for a body: the body kept, grafting its edge when asked and when the body
    /// would go eagerly on its path; `gone` when it is no longer kept.
    pub(crate) fn wanted(&mut self, from: MemberKey, origin: MemberKey, selector: &Selector, graft: bool, now: u64) -> Vec<Action> {
        self.trim(now);
        let Some(kept) = self.kept.get(&(origin, selector.clone())) else {
            return vec![Action::Gone { to: from, origin, selector: selector.clone() }];
        };
        let size = kept.message.body.len();
        let eligible = self.neighbours.get(&from).is_some_and(|neighbour| self.eager_for(neighbour.class, size));
        let message = Arc::clone(&kept.message);
        if graft && eligible {
            self.edge(from, origin, true);
        }
        vec![Action::Body { to: from, message }]
    }

    /// The neighbour asked for a body answered it no longer keeps it: the next announcer is asked
    /// at once. An answer from another neighbour than the one asked changes nothing.
    pub(crate) fn gone(&mut self, from: MemberKey, origin: MemberKey, selector: &Selector, now: u64) -> Vec<Action> {
        let key = (origin, selector.clone());
        if self.missing.get(&key).is_none_or(|missing| missing.asked != Some(from)) {
            return Vec::new();
        }
        self.next(&key, now, true)
    }

    /// The waits whose deadline passed ask their next announcer, or are lost; the bodies kept past
    /// their time are dropped.
    pub(crate) fn due(&mut self, now: u64) -> Vec<Action> {
        self.trim(now);
        let mut actions = Vec::new();
        while self.deadlines.first().is_some_and(|(at, _)| *at <= now) {
            let Some((_, key)) = self.deadlines.pop_first() else {
                break;
            };
            actions.extend(self.next(&key, now, false));
        }
        actions
    }

    /// The earliest deadline of the waits, for the group's one timer.
    pub(crate) fn wake(&self) -> Option<u64> {
        self.deadlines.first().map(|(at, _)| *at)
    }

    /// The link that carries a neighbour.
    pub(crate) fn link(&self, peer: MemberKey) -> Option<LinkId> {
        self.neighbours.get(&peer).map(|neighbour| neighbour.link)
    }

    /// The slot a neighbour holds.
    pub(crate) fn slot(&self, peer: MemberKey) -> Option<u8> {
        self.neighbours.get(&peer).map(|neighbour| neighbour.slot)
    }

    /// The neighbour a link carries.
    pub(crate) fn carried_by(&self, link: LinkId) -> Option<MemberKey> {
        self.neighbours.iter().find(|(_, neighbour)| neighbour.link == link).map(|(peer, _)| *peer)
    }

    /// Whether a member is a neighbour.
    pub(crate) fn is_neighbour(&self, peer: MemberKey) -> bool {
        self.neighbours.contains_key(&peer)
    }

    /// Whether a neighbour's link is open.
    pub(crate) fn is_up(&self, peer: MemberKey) -> bool {
        self.neighbours.get(&peer).is_some_and(|neighbour| neighbour.up)
    }

    /// The neighbours, with the links that carry them.
    pub(crate) fn neighbours(&self) -> Vec<(MemberKey, LinkId)> {
        self.neighbours.iter().map(|(peer, neighbour)| (*peer, neighbour.link)).collect()
    }

    /// The waits open, and the bodies kept: what the tree holds now.
    #[cfg(test)]
    pub(crate) fn sizes(&self) -> (usize, usize) {
        (self.missing.len(), self.kept.len())
    }

    /// Whether a neighbour is eager in an origin's tree — every neighbour is, in a tree not made
    /// yet —; `None` for a member that is no neighbour.
    #[cfg(test)]
    pub(crate) fn in_tree(&self, peer: MemberKey, origin: MemberKey) -> Option<bool> {
        let neighbour = self.neighbours.get(&peer)?;
        Some(self.origins.get(&origin).is_none_or(|source| source.eager & bit(neighbour.slot) != 0))
    }

    /// Whether a wait for exactly this body is open.
    #[cfg(test)]
    pub(crate) fn waits_for(&self, origin: MemberKey, selector: &Selector) -> bool {
        self.missing.contains_key(&(origin, selector.clone()))
    }

    /// An origin's parent and trial candidate.
    #[cfg(test)]
    pub(crate) fn standing(&self, origin: MemberKey) -> (Option<MemberKey>, Option<MemberKey>) {
        let source = self.origins.get(&origin);
        source.map_or((None, None), |source| (source.parent, source.trial.as_ref().map(|trial| trial.candidate)))
    }
}

#[cfg(test)]
mod tests;

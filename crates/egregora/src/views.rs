//! The views of one group (`specs/002-views`; research R9, R12).
//!
//! The active view holds the neighbours, each holding this member in turn; the reserve holds
//! members to dial when a neighbour is lost. A member joins through its contacts, in order; the
//! contact takes it, answers, and sends a join walking from each of its other neighbours: where a
//! walk ends, a member dials the joiner and asks to become its neighbour; three hops before, one
//! keeps it in its reserve ([LIT-HYPARVIEW] §4, `contracts/wire.md`). A lost neighbour is replaced
//! from the reserve, one request at a time, high in priority only when no neighbour is left.
//!
//! Nothing here runs on a timer but three deadlines: an answer's, a member's wait before it is
//! dialed again, and the contacts' back-off (Principle XVI). The views change on events alone.

use std::collections::BTreeMap;

use crate::contract::{Action, Address, CloseReason, GroupId, LinkId, Member, MemberKey, TimerKind};
use crate::core::links::Links;
use crate::core::{Ctx, Dropped, GroupEvent, Views as Snapshot};
use crate::wire::{self, MAX_HOPS, Message};

/// The active walk's length, in hops (`specs/002-views`, *Limits*).
pub const ACTIVE_WALK: u8 = MAX_HOPS;

/// The reserve walk's length, in hops (`specs/002-views`, *Limits*).
pub const RESERVE_WALK: u8 = 3;

/// The first wait before a member is dialed again, in milliseconds.
pub const FIRST_WAIT: u64 = 1_000;

/// The longest wait before a member is dialed again, in milliseconds.
pub const LAST_WAIT: u64 = 60_000;

/// The failed dials in a row after which a member leaves the reserve.
pub const MAX_FAILURES: u8 = 5;

/// The deadline of an answer to a join or a neighbour request, in milliseconds.
pub const ANSWER_DEADLINE: u64 = 5_000;

/// A step of the views (`specs/002-views` FR-011).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// Joining through a contact.
    Join,
    /// Taking a joiner where a walk ended.
    Take,
    /// Dropping a neighbour.
    Drop,
    /// Asking a member of the reserve to become a neighbour.
    Ask,
    /// Dialing a member.
    Dial,
    /// Leaving the group.
    Leave,
}

impl std::fmt::Display for Operation {
    /// The step's name.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Operation::Join => "join",
            Operation::Take => "take",
            Operation::Drop => "drop",
            Operation::Ask => "ask",
            Operation::Dial => "dial",
            Operation::Leave => "leave",
        })
    }
}

/// Why a step of the views failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Cause {
    /// The member refused.
    #[error("the member refused")]
    Refused,
    /// No answer came within the deadline.
    #[error("no answer within the deadline of {limit_ms} ms")]
    NoAnswer {
        /// The deadline.
        limit_ms: u64,
    },
    /// The dial failed.
    #[error("the dial failed: {cause}")]
    Dial {
        /// The network layer's reason.
        cause: String,
    },
    /// The link closed before the step ended.
    #[error("the link closed: {reason}")]
    Lost {
        /// Why it closed.
        reason: CloseReason,
    },
    /// No link to the member opened.
    #[error("no link to the member opened")]
    Unreachable,
    /// The address led to another key, or to none.
    #[error("the address leads to another key: {found:?}")]
    OtherKey {
        /// The key proven there.
        found: Option<MemberKey>,
    },
    /// The member failed the most dials in a row the reserve allows.
    #[error("{limit} failed dials in a row, the limit")]
    Failures {
        /// The limit.
        limit: u8,
    },
}

/// A step of the views that failed: which, with whom, and why (`specs/002-views` FR-011).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{operation} with {member} failed: {cause}")]
pub struct Error {
    /// The step.
    pub operation: Operation,
    /// The member, with its key and address.
    pub member: Member,
    /// Why, with the limit involved.
    #[source]
    pub cause: Cause,
}

/// What a request this member made is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Joining through a contact.
    Join,
    /// Asking a member of the reserve, high or low in priority.
    Ask {
        /// High priority.
        high: bool,
    },
    /// Taking a joiner where a walk ended.
    Take,
}

impl Step {
    /// The operation an error names.
    fn operation(self) -> Operation {
        match self {
            Step::Join => Operation::Join,
            Step::Ask { .. } => Operation::Ask,
            Step::Take => Operation::Take,
        }
    }
}

/// A request this member made, from its dial to its answer.
struct Pending {
    step: Step,
    member: Member,
    /// A dial of this request awaits its result.
    dialing: bool,
    /// This request dialed once already.
    dialed: bool,
    /// The link the request was sent on.
    link: Option<LinkId>,
    /// When it was sent.
    sent_at: u64,
}

/// A member of the reserve.
struct Entry {
    member: Member,
    /// The wait after its next failure.
    wait: u64,
    /// Its failed dials in a row.
    failures: u8,
    /// The instant it may be dialed again.
    due: u64,
    /// It refused a request in the current round of repair.
    asked: bool,
    /// It was a neighbour until its link broke: the likeliest member with room, asked first.
    lost: bool,
}

/// A neighbour.
struct Neighbour {
    member: Member,
    link: LinkId,
}

/// The progress of a join through the contacts.
struct Joining {
    /// The next contact to try.
    next: usize,
    /// The back-off after every contact failed.
    wait: u64,
    /// While set, the instant the contacts are tried again.
    until: Option<u64>,
}

impl Joining {
    /// A join from the first contact, with the first back-off.
    fn fresh() -> Joining {
        Joining { next: 0, wait: FIRST_WAIT, until: None }
    }
}

/// The views of one group.
pub(crate) struct Views {
    own: Member,
    group: GroupId,
    max_active: usize,
    max_reserve: usize,
    active: BTreeMap<MemberKey, Neighbour>,
    reserve: Vec<Entry>,
    pending: BTreeMap<MemberKey, Pending>,
    contacts: Vec<Member>,
    joining: Option<Joining>,
    redial_at: Option<u64>,
}

impl Views {
    /// Empty views for this member, `own`, in a group, with the sizes the configuration set.
    pub(crate) fn new(own: Member, group: GroupId, max_active: usize, max_reserve: usize) -> Views {
        Views {
            own,
            group,
            max_active,
            max_reserve,
            active: BTreeMap::new(),
            reserve: Vec::new(),
            pending: BTreeMap::new(),
            contacts: Vec::new(),
            joining: None,
            redial_at: None,
        }
    }

    /// Tells the application something about the views.
    fn emit(&self, cx: &mut Ctx<'_>, event: GroupEvent) {
        cx.event(self.group, event);
    }

    /// Tells the application a step failed.
    fn failed(&self, cx: &mut Ctx<'_>, operation: Operation, member: Member, cause: Cause) {
        self.emit(cx, GroupEvent::Failed(Error { operation, member, cause }));
    }

    /// The position of a member in the reserve.
    fn reserve_at(&self, key: MemberKey) -> Option<usize> {
        self.reserve.iter().position(|entry| entry.member.key == key)
    }

    /// Takes a member out of the reserve: the one place the reserve shrinks.
    fn drop_reserve(&mut self, cx: &mut Ctx<'_>, at: usize, why: Dropped) {
        let entry = self.reserve.remove(at);
        self.emit(cx, GroupEvent::ReserveDropped { member: entry.member, why });
    }

    /// Keeps a member in the reserve — never the member itself nor a neighbour; a full reserve
    /// drops one at random for it (002 FR-003); a neighbour whose link broke is marked `lost`, to
    /// be asked first. The one place the reserve grows.
    fn put_reserve(&mut self, cx: &mut Ctx<'_>, member: Member, lost: bool) {
        if member.key == self.own.key || self.active.contains_key(&member.key) || self.reserve_at(member.key).is_some() {
            return;
        }
        if self.reserve.len() >= self.max_reserve {
            let at = cx.draw(self.reserve.len());
            self.drop_reserve(cx, at, Dropped::Replaced);
        }
        let entry = Entry { member: member.clone(), wait: FIRST_WAIT, failures: 0, due: cx.now, asked: false, lost };
        self.reserve.push(entry);
        self.emit(cx, GroupEvent::ReserveTaken(member));
    }

    /// Takes a neighbour out of the active view: the one place it shrinks.
    fn drop_neighbour(&mut self, cx: &mut Ctx<'_>, key: MemberKey, why: Dropped) -> Option<Neighbour> {
        let neighbour = self.active.remove(&key)?;
        self.emit(cx, GroupEvent::NeighbourDropped { member: neighbour.member.clone(), why });
        Some(neighbour)
    }

    /// Takes a member as a neighbour on a link: a full active view first drops one at random,
    /// handing it the newcomer's join at its end — so the place it loses may go to the newcomer —,
    /// telling it, and keeping it in the reserve (002 FR-002). The one place the active view grows.
    fn take_neighbour(&mut self, links: &mut Links, cx: &mut Ctx<'_>, member: Member, link: LinkId) {
        if self.active.contains_key(&member.key) {
            return;
        }
        if self.active.len() >= self.max_active {
            let keys: Vec<MemberKey> = self.active.keys().copied().collect();
            let victim = keys[cx.draw(keys.len())];
            if let Some(dropped) = self.drop_neighbour(cx, victim, Dropped::MadeRoom) {
                links.send(cx, dropped.link, &Message::ForwardJoin { member: member.clone(), hops: 0 });
                links.send(cx, dropped.link, &Message::Disconnect);
                links.close(cx, dropped.link, CloseReason::Disconnected);
                self.put_reserve(cx, dropped.member, false);
            }
        }
        if let Some(at) = self.reserve_at(member.key) {
            self.drop_reserve(cx, at, Dropped::Neighbour);
        }
        self.pending.remove(&member.key);
        self.active.insert(member.key, Neighbour { member: member.clone(), link });
        self.emit(cx, GroupEvent::NeighbourTaken(member));
    }

    /// Starts a new round of repair: every member of the reserve may be asked again.
    fn new_round(&mut self) {
        for entry in &mut self.reserve {
            entry.asked = false;
        }
    }

    /// Closes a link that carries no neighbour and no request of this member's (002 FR-008).
    fn tidy(&mut self, links: &mut Links, cx: &mut Ctx<'_>, link: LinkId, reason: CloseReason) {
        let Some(peer) = links.peer(link) else {
            return;
        };
        if !self.active.contains_key(&peer) && !self.pending.contains_key(&peer) {
            links.close(cx, link, reason);
        }
    }

    /// Counts a failed dial of a member of the reserve: it waits twice as long before the next,
    /// and leaves the reserve at the limit (002 FR-005).
    fn count_failure(&mut self, cx: &mut Ctx<'_>, key: MemberKey) {
        let Some(at) = self.reserve_at(key) else {
            return;
        };
        let entry = &mut self.reserve[at];
        entry.failures += 1;
        if entry.failures >= MAX_FAILURES {
            let member = entry.member.clone();
            self.drop_reserve(cx, at, Dropped::Failures { limit: MAX_FAILURES });
            self.failed(cx, Operation::Dial, member, Cause::Failures { limit: MAX_FAILURES });
            return;
        }
        entry.due = cx.now + entry.wait;
        entry.wait = (entry.wait * 2).min(LAST_WAIT);
        entry.lost = false;
    }

    /// Ends a request that failed, telling the application; a refused member is not asked again in
    /// this round, a failed one waits, and a joiner that refused stays in the reserve.
    fn fail(&mut self, cx: &mut Ctx<'_>, key: MemberKey, cause: Cause) {
        let Some(pending) = self.pending.remove(&key) else {
            return;
        };
        let (step, member) = (pending.step, pending.member);
        match (&cause, step) {
            (Cause::Refused, Step::Take) => self.put_reserve(cx, member.clone(), false),
            (Cause::Refused, _) => {
                if let Some(at) = self.reserve_at(key) {
                    self.reserve[at].asked = true;
                }
            }
            (Cause::OtherKey { found }, _) => {
                if let Some(at) = self.reserve_at(key) {
                    self.drop_reserve(cx, at, Dropped::OtherKey { found: *found });
                }
            }
            (_, Step::Take) => {}
            _ => self.count_failure(cx, key),
        }
        self.failed(cx, step.operation(), member, cause);
    }

    /// Sends a request on a link whose hellos agreed, and sets the deadline of its answer.
    fn send_request(&mut self, links: &mut Links, cx: &mut Ctx<'_>, key: MemberKey, link: LinkId) {
        let Some(pending) = self.pending.get_mut(&key) else {
            return;
        };
        pending.link = Some(link);
        pending.sent_at = cx.now;
        let message = match pending.step {
            Step::Join => Message::Join { member: self.own.clone() },
            Step::Ask { high } => Message::Neighbour { high },
            Step::Take => Message::Neighbour { high: false },
        };
        links.send(cx, link, &message);
        cx.act(Action::Timer { at: cx.now + ANSWER_DEADLINE, what: TimerKind::Answer(link) });
    }

    /// Moves one request on: sent on the member's agreed link; waiting while a link or a dial is
    /// under way; dialed once, through the adapter only (002 FR-008); failed when nothing reaches
    /// the member any more.
    fn advance_one(&mut self, links: &mut Links, cx: &mut Ctx<'_>, key: MemberKey) {
        let Some(pending) = self.pending.get_mut(&key) else {
            return;
        };
        if pending.link.is_some() || pending.dialing {
            return;
        }
        if let Some(link) = links.agreed(key) {
            self.send_request(links, cx, key, link);
        } else if links.reaches(key) {
            // The link opens, and its hello comes.
        } else if !pending.dialed {
            pending.dialing = true;
            pending.dialed = true;
            cx.act(Action::Dial(pending.member.address.clone()));
        } else {
            self.fail(cx, key, Cause::Unreachable);
        }
    }

    /// Starts a request to a member that is neither this member, a neighbour, nor already asked.
    fn begin(&mut self, links: &mut Links, cx: &mut Ctx<'_>, member: Member, step: Step) {
        let key = member.key;
        if key == self.own.key || self.active.contains_key(&key) || self.pending.contains_key(&key) {
            return;
        }
        let pending = Pending { step, member, dialing: false, dialed: false, link: None, sent_at: cx.now };
        self.pending.insert(key, pending);
        self.advance_one(links, cx, key);
    }

    /// Ends a request with its answer, measuring the round trip where the adapter gives none.
    fn answer(&mut self, links: &mut Links, cx: &mut Ctx<'_>, key: MemberKey, link: LinkId, accepted: bool) {
        let Some(pending) = self.pending.get(&key).filter(|pending| pending.link == Some(link)) else {
            return;
        };
        if !cx.capabilities.rtt {
            links.rtt(link, cx.now.saturating_sub(pending.sent_at));
        }
        let (step, member) = (pending.step, pending.member.clone());
        if !accepted {
            self.fail(cx, key, Cause::Refused);
            self.tidy(links, cx, link, CloseReason::Refused);
            return;
        }
        if step == Step::Join {
            self.joining = None;
        }
        self.take_neighbour(links, cx, member, link);
    }

    /// The members of the reserve that may be asked now, and the earliest instant another may.
    fn candidates(&self, links: &Links, now: u64) -> (Vec<usize>, Option<u64>) {
        let mut ready = Vec::new();
        let mut later: Option<u64> = None;
        for (at, entry) in self.reserve.iter().enumerate() {
            let key = entry.member.key;
            if entry.asked || links.reaches(key) || self.pending.contains_key(&key) {
                continue;
            }
            if entry.due <= now {
                ready.push(at);
            } else {
                later = Some(later.map_or(entry.due, |at| at.min(entry.due)));
            }
        }
        (ready, later)
    }

    /// Moves every request that awaits a link on.
    fn advance(&mut self, links: &mut Links, cx: &mut Ctx<'_>) {
        let keys: Vec<MemberKey> = self.pending.iter().filter(|(_, p)| p.link.is_none()).map(|(key, _)| *key).collect();
        for key in keys {
            self.advance_one(links, cx, key);
        }
    }

    /// Joins through the contacts, in order, while no neighbour is left: one at a time; after the
    /// last, the application is told, and they are tried again after the back-off (002 FR-001).
    /// A member whose reserve is spent and whose neighbours are all gone joins again.
    fn progress_join(&mut self, links: &mut Links, cx: &mut Ctx<'_>) {
        if self.joining.is_none() {
            let (ready, later) = self.candidates(links, cx.now);
            let spent = ready.is_empty() && later.is_none();
            if self.active.is_empty() && !self.contacts.is_empty() && self.pending.is_empty() && spent {
                self.joining = Some(Joining::fresh());
            }
        }
        if self.pending.values().any(|pending| pending.step == Step::Join) {
            return;
        }
        let Some(joining) = &mut self.joining else {
            return;
        };
        if !self.active.is_empty() {
            self.joining = None;
            return;
        }
        if joining.until.is_some() {
            return;
        }
        while joining.next < self.contacts.len() {
            let contact = self.contacts[joining.next].clone();
            joining.next += 1;
            if self.pending.contains_key(&contact.key) {
                continue;
            }
            self.begin(links, cx, contact, Step::Join);
            return;
        }
        let (tried, wait) = (self.contacts.len(), joining.wait);
        joining.next = 0;
        joining.until = Some(cx.now + wait);
        joining.wait = (wait * 2).min(LAST_WAIT);
        cx.act(Action::Timer { at: cx.now + wait, what: TimerKind::Contacts(self.group) });
        self.emit(cx, GroupEvent::NoContactAnswered { contacts: tried, retry_in_ms: wait });
    }

    /// While the active view has room and no request of this member's awaits an answer, asks a
    /// member of the reserve drawn at random among those whose wait has passed — a neighbour whose
    /// link broke first, for it lost a neighbour too; high in priority only with no neighbour
    /// left; when none may be asked yet, sets one timer, at the earliest wait's end (002 FR-004 to
    /// FR-006).
    fn fill(&mut self, links: &mut Links, cx: &mut Ctx<'_>) {
        if self.active.len() >= self.max_active {
            return;
        }
        if self.pending.values().any(|pending| matches!(pending.step, Step::Join | Step::Ask { .. })) {
            return;
        }
        let (mut ready, later) = self.candidates(links, cx.now);
        if ready.iter().any(|at| self.reserve[*at].lost) {
            ready.retain(|at| self.reserve[*at].lost);
        }
        if !ready.is_empty() {
            let member = self.reserve[ready[cx.draw(ready.len())]].member.clone();
            let high = self.active.is_empty();
            self.begin(links, cx, member, Step::Ask { high });
            return;
        }
        if let Some(due) = later
            && self.redial_at.is_none_or(|at| due < at)
        {
            self.redial_at = Some(due);
            cx.act(Action::Timer { at: due, what: TimerKind::Redial(self.group) });
        }
    }

    /// After every event: requests moved on, the join, then the repair.
    fn settle(&mut self, links: &mut Links, cx: &mut Ctx<'_>) {
        self.advance(links, cx);
        self.progress_join(links, cx);
        self.fill(links, cx);
    }

    /// A join reached this member through a link (002 FR-001): the joiner, who must be the link's
    /// own peer, becomes a neighbour, is answered, and its join walks on as one walk fewer than the
    /// active view holds, spread over the other neighbours — so a contact with few neighbours still
    /// brings the joiner a full view.
    fn joined(&mut self, links: &mut Links, cx: &mut Ctx<'_>, link: LinkId, peer: MemberKey, joiner: Member) {
        if joiner.key != peer {
            let error = wire::Error { kind: wire::Kind::Join, offset: 0, cause: wire::Cause::NotThePeer };
            links.refuse(cx, link, CloseReason::Malformed { error });
            return;
        }
        if self.active.contains_key(&peer) {
            links.send(cx, link, &Message::NeighbourAnswer { accepted: true });
            return;
        }
        self.take_neighbour(links, cx, joiner.clone(), link);
        links.send(cx, link, &Message::NeighbourAnswer { accepted: true });
        let walk = Message::ForwardJoin { member: joiner, hops: ACTIVE_WALK };
        let others: Vec<LinkId> = self.active.iter().filter(|(key, _)| **key != peer).map(|(_, n)| n.link).collect();
        if others.is_empty() {
            return;
        }
        for at in 0..self.max_active - 1 {
            links.send(cx, others[at % others.len()], &walk);
        }
    }

    /// A join walked to this member from a neighbour (002 FR-001): it ends at its last two hops,
    /// where this member takes the joiner; three hops before, it keeps it in its reserve; elsewhere
    /// it walks on to a neighbour drawn at random, never the joiner. A walk that reaches a neighbour
    /// of the joiner walks on — the spare hop is for that — and stops there at its very last.
    fn walked(&mut self, links: &mut Links, cx: &mut Ctx<'_>, peer: MemberKey, joiner: Member, hops: u8) {
        if !self.active.contains_key(&peer) || joiner.key == self.own.key {
            return;
        }
        let holds = self.active.contains_key(&joiner.key);
        let others: Vec<LinkId> = self
            .active
            .iter()
            .filter(|(key, _)| **key != peer && **key != joiner.key)
            .map(|(_, n)| n.link)
            .collect();
        if holds && (hops == 0 || others.is_empty()) {
            return;
        }
        if !holds && (hops <= 1 || others.is_empty()) {
            self.begin(links, cx, joiner, Step::Take);
            return;
        }
        if hops == RESERVE_WALK {
            self.put_reserve(cx, joiner.clone(), false);
        }
        let next = others[cx.draw(others.len())];
        links.send(cx, next, &Message::ForwardJoin { member: joiner, hops: hops - 1 });
    }

    /// A member asks to become a neighbour (002 FR-004): high priority is always accepted, low
    /// only with room; a refusal closes the link unless it carries a request of this member's.
    fn asked(&mut self, links: &mut Links, cx: &mut Ctx<'_>, link: LinkId, peer: MemberKey, high: bool) {
        if self.active.contains_key(&peer) {
            links.send(cx, link, &Message::NeighbourAnswer { accepted: true });
            return;
        }
        if !high && self.active.len() >= self.max_active {
            links.send(cx, link, &Message::NeighbourAnswer { accepted: false });
            if let Some(address) = links.address(link) {
                self.put_reserve(cx, Member { key: peer, address }, false);
            }
            self.tidy(links, cx, link, CloseReason::Refused);
            return;
        }
        let address = match self.reserve_at(peer) {
            Some(at) => self.reserve[at].member.address.clone(),
            None => links.address(link).unwrap_or_else(|| self.own.address.clone()),
        };
        self.take_neighbour(links, cx, Member { key: peer, address }, link);
        links.send(cx, link, &Message::NeighbourAnswer { accepted: true });
    }

    /// A neighbour made room and dropped this member: it leaves the active view for the reserve,
    /// and a new round of repair starts (002 FR-002).
    fn disconnected(&mut self, links: &mut Links, cx: &mut Ctx<'_>, link: LinkId, peer: MemberKey) {
        if self.active.get(&peer).is_some_and(|neighbour| neighbour.link == link)
            && let Some(neighbour) = self.drop_neighbour(cx, peer, Dropped::Disconnected)
        {
            self.put_reserve(cx, neighbour.member, false);
            self.new_round();
        }
        self.tidy(links, cx, link, CloseReason::Disconnected);
    }

    /// A member leaves the group: out of both views, its requests dropped, its link closed, and a
    /// new round of repair (002 FR-007).
    fn goodbye(&mut self, links: &mut Links, cx: &mut Ctx<'_>, link: LinkId, peer: MemberKey) {
        if self.drop_neighbour(cx, peer, Dropped::Goodbye).is_some() {
            self.new_round();
        }
        if let Some(at) = self.reserve_at(peer) {
            self.drop_reserve(cx, at, Dropped::Goodbye);
        }
        self.pending.remove(&peer);
        links.close(cx, link, CloseReason::Goodbye);
    }

    /// The application gave contacts: kept to join through, fed to the reserve, and joined through
    /// at once while no neighbour is held (002 FR-001, FR-003).
    pub(crate) fn contacts(&mut self, links: &mut Links, cx: &mut Ctx<'_>, members: Vec<Member>) {
        self.contacts = members.into_iter().filter(|member| member.key != self.own.key).collect();
        for member in self.contacts.clone() {
            self.put_reserve(cx, member, false);
        }
        if self.active.is_empty() && !self.contacts.is_empty() {
            self.joining = Some(Joining::fresh());
        }
        self.settle(links, cx);
    }

    /// A link this member dialed opened — kept or not: the request that dialed it goes on, unless
    /// the address proved another key, which drops the member from the reserve (002 FR-003).
    pub(crate) fn opened(
        &mut self,
        links: &mut Links,
        cx: &mut Ctx<'_>,
        link: LinkId,
        address: &Address,
        peer: Option<MemberKey>,
        kept: bool,
    ) {
        let waiting = self.pending.iter_mut().find(|(_, pending)| pending.dialing && pending.member.address == *address);
        match waiting {
            Some((key, pending)) => {
                pending.dialing = false;
                let key = *key;
                if peer != Some(key) {
                    self.fail(cx, key, Cause::OtherKey { found: peer });
                    if kept {
                        self.tidy(links, cx, link, CloseReason::Unneeded);
                    }
                }
            }
            None if kept => self.tidy(links, cx, link, CloseReason::Unneeded),
            None => {}
        }
        self.settle(links, cx);
    }

    /// A dial failed: its request fails, and the member waits before the next (002 FR-005).
    pub(crate) fn dial_failed(&mut self, links: &mut Links, cx: &mut Ctx<'_>, address: &Address, cause: String) {
        let waiting = self.pending.iter_mut().find(|(_, pending)| pending.dialing && pending.member.address == *address);
        if let Some((key, pending)) = waiting {
            pending.dialing = false;
            let key = *key;
            self.fail(cx, key, Cause::Dial { cause });
        }
        self.settle(links, cx);
    }

    /// A link's hellos agreed: requests waiting for it are sent.
    pub(crate) fn agreed(&mut self, links: &mut Links, cx: &mut Ctx<'_>) {
        self.settle(links, cx);
    }

    /// A message of the views arrived on an agreed link.
    pub(crate) fn message(&mut self, links: &mut Links, cx: &mut Ctx<'_>, link: LinkId, peer: MemberKey, message: Message) {
        match message {
            Message::Join { member } => self.joined(links, cx, link, peer, member),
            Message::ForwardJoin { member, hops } => self.walked(links, cx, peer, member, hops),
            Message::Neighbour { high } => self.asked(links, cx, link, peer, high),
            Message::NeighbourAnswer { accepted } => self.answer(links, cx, peer, link, accepted),
            Message::Disconnect => self.disconnected(links, cx, link, peer),
            Message::Goodbye => self.goodbye(links, cx, link, peer),
            _ => {}
        }
        self.settle(links, cx);
    }

    /// A link is gone: a neighbour on it is lost — kept in the reserve, to be asked first, unless
    /// it said goodbye — and a request sent on it fails (002 FR-003, FR-004).
    pub(crate) fn closed(&mut self, links: &mut Links, cx: &mut Ctx<'_>, link: LinkId, peer: MemberKey, reason: CloseReason) {
        if self.active.get(&peer).is_some_and(|neighbour| neighbour.link == link)
            && let Some(neighbour) = self.drop_neighbour(cx, peer, Dropped::Lost { reason: reason.clone() })
        {
            if reason != CloseReason::Goodbye {
                self.put_reserve(cx, neighbour.member, true);
            }
            self.new_round();
        }
        if self.pending.get(&peer).is_some_and(|pending| pending.link == Some(link)) {
            self.fail(cx, peer, Cause::Lost { reason });
        }
        self.settle(links, cx);
    }

    /// The answer to a request sent on a link did not come in time: the request is refused and its
    /// link closed (002 FR-004, research R12).
    pub(crate) fn answer_deadline(&mut self, links: &mut Links, cx: &mut Ctx<'_>, link: LinkId) {
        let waiting = self.pending.iter().find(|(_, pending)| pending.link == Some(link)).map(|(key, _)| *key);
        if let Some(key) = waiting {
            self.fail(cx, key, Cause::NoAnswer { limit_ms: ANSWER_DEADLINE });
            if !self.active.contains_key(&key) {
                links.close(cx, link, CloseReason::NoAnswer { limit_ms: ANSWER_DEADLINE });
            }
        }
        self.settle(links, cx);
    }

    /// Whether a link to `peer` carries a neighbour or a request of this member's.
    pub(crate) fn busy(&self, peer: MemberKey) -> bool {
        self.active.contains_key(&peer) || self.pending.contains_key(&peer)
    }

    /// A member's wait in the reserve ended: the repair goes on.
    pub(crate) fn redial(&mut self, links: &mut Links, cx: &mut Ctx<'_>) {
        if self.redial_at.is_some_and(|at| at <= cx.now) {
            self.redial_at = None;
        }
        self.settle(links, cx);
    }

    /// The contacts' back-off ended: they are tried again, from the first.
    pub(crate) fn retry_contacts(&mut self, links: &mut Links, cx: &mut Ctx<'_>) {
        if let Some(joining) = &mut self.joining
            && joining.until.is_some_and(|until| until <= cx.now)
        {
            joining.until = None;
        }
        self.settle(links, cx);
    }

    /// The member leaves: a goodbye to each neighbour, every link closed, both views emptied
    /// (002 FR-007).
    pub(crate) fn leave(&mut self, links: &mut Links, cx: &mut Ctx<'_>) {
        for neighbour in self.active.values() {
            links.send(cx, neighbour.link, &Message::Goodbye);
        }
        for link in links.ids() {
            links.close(cx, link, CloseReason::Goodbye);
        }
        self.active.clear();
        self.reserve.clear();
        self.pending.clear();
        self.joining = None;
    }

    /// The neighbours, each with the link that carries it, by key.
    pub(crate) fn neighbours(&self) -> impl Iterator<Item = (MemberKey, LinkId)> + '_ {
        self.active.iter().map(|(key, neighbour)| (*key, neighbour.link))
    }

    /// Both views, whole: neighbours by key, the reserve in its order.
    pub(crate) fn snapshot(&self) -> Snapshot {
        Snapshot {
            active: self.active.values().map(|neighbour| neighbour.member.clone()).collect(),
            reserve: self.reserve.iter().map(|entry| entry.member.clone()).collect(),
        }
    }
}

#[cfg(test)]
mod tests;

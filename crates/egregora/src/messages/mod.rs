//! A group's messages (`specs/003-messages`; research R1 to R16).
//!
//! What a member publishes reaches every member of its group once: signed by its origin, checked —
//! the window, then the signature, then the judge — before it is applied or passed on, and carried
//! as a body along its origin's tree and as a name elsewhere. One [`Messages`] per group, beside the
//! views, in the core's group: it does no input or output, and gives what to send, to whom, and
//! what to tell the application, as [`Out`]s.

pub mod limits;
pub(crate) mod signed;
pub(crate) mod tree;
pub(crate) mod window;

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::sync::Arc;
use alloc::vec::Vec;

pub use limits::Limits;
pub use signed::Signer;

use crate::contract::{GroupId, LinkId, MemberKey, PathClass};
use crate::core::{ConfigError, GroupEvent};
use crate::wire::{self, Announcement, Content, MAX_BODY, MAX_CONTENT, MAX_CREDENTIAL, Message, Selector, Signed};
use signed::Key;
use tree::{Action, Tree, selector_of};
use window::Windows;

/// A message's name: its origin, the origin's incarnation, and its sequence in it, counted from 1
/// (`specs/003-messages` FR-001).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name {
    /// The member that published it.
    pub origin: MemberKey,
    /// Its incarnation.
    pub incarnation: u64,
    /// Its sequence.
    pub sequence: u64,
}

/// The judge's answer about an origin (`specs/003-messages` FR-004).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// A member of the group: its messages are taken.
    Member,
    /// Not a member: its messages are dropped and counted.
    NotMember,
    /// Not known yet: its messages are held, neither applied nor passed on, until the application
    /// asks for them to be judged again.
    Hold,
}

/// The application's answer to whether an origin is a member of a group, from its key and the
/// credential that travelled with its messages (`specs/003-messages` FR-004, FR-005). Asked once per
/// origin, and again when its credential changes or the application says the judge changed.
pub trait Judge: Send + 'static {
    /// Whether `member` belongs to the group.
    fn judge(&self, member: &MemberKey, credential: Option<&[u8]>) -> Verdict;
}

/// A group's counts of what its messages refused, one per reason (`specs/003-messages` FR-016).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Refusals {
    /// Messages whose signature did not check.
    pub signature: u64,
    /// Messages of an origin the judge refused.
    pub not_member: u64,
    /// Messages held for the judge, dropped past the bound.
    pub held_dropped: u64,
    /// Messages of an earlier incarnation than their origin's latest.
    pub earlier: u64,
    /// Messages already applied.
    pub repeated: u64,
    /// Messages too far behind their origin's latest to be told from a repeat.
    pub late: u64,
    /// Messages of the member itself, come back.
    pub own: u64,
    /// Messages, and credentials, of a new origin past the bound of origins.
    pub origins: u64,
    /// Frames of names that would open more waits than the bounds.
    pub waits: u64,
    /// Origins with no room for their tree.
    pub trees: u64,
    /// Names dropped, the oldest first, past a neighbour's lane.
    pub names_dropped: u64,
    /// Bodies that did not fit a full link's lane, sent as their names.
    pub bodies_named: u64,
    /// Messages from a member that is not a neighbour.
    pub not_neighbour: u64,
    /// Credentials past the bound of the bytes of credentials.
    pub credentials: u64,
}

/// Why a publish was refused (`specs/003-messages` FR-001, FR-018).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PublishError {
    /// The body is over the bound.
    #[error("publish refused: a body of {size} bytes is over the limit of {limit} bytes")]
    TooLarge {
        /// The body's size.
        size: usize,
        /// The bound.
        limit: usize,
    },
    /// The content name is empty or over the bound.
    #[error("publish refused: a content name of {size} bytes is outside 1 to {limit} bytes")]
    Content {
        /// The content name's size.
        size: usize,
        /// The bound.
        limit: usize,
    },
    /// The sequence would pass its largest value.
    #[error("publish refused: the sequence of incarnation {incarnation} reached its largest value")]
    Exhausted {
        /// The incarnation.
        incarnation: u64,
    },
    /// The member does not belong to the group.
    #[error("publish refused: this member does not belong to the group {group}")]
    NotJoined {
        /// The group.
        group: GroupId,
    },
    /// The host stopped.
    #[error("publish failed: the host stopped")]
    Stopped,
}

/// Why a body to one neighbour was refused (`specs/003-messages` FR-014, FR-018).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SendToError {
    /// The member is not a neighbour.
    #[error("send refused: {member} is not a neighbour")]
    NotNeighbour {
        /// The member.
        member: MemberKey,
    },
    /// The neighbour's link closed.
    #[error("send refused: the link to {member} closed")]
    Closed {
        /// The member.
        member: MemberKey,
    },
    /// The body is over the bound.
    #[error("send refused: a body of {size} bytes is over the limit of {limit} bytes")]
    TooLarge {
        /// The body's size.
        size: usize,
        /// The bound.
        limit: usize,
    },
    /// The member does not belong to the group.
    #[error("send refused: this member does not belong to the group {group}")]
    NotJoined {
        /// The group.
        group: GroupId,
    },
    /// The host stopped.
    #[error("send failed: the host stopped")]
    Stopped,
}

/// What the group's messages ask of the group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Out {
    /// Send a message to a neighbour.
    Send {
        /// The neighbour.
        to: MemberKey,
        /// The message.
        message: Message,
    },
    /// Queue a name in a neighbour's lane.
    Name {
        /// The neighbour.
        to: MemberKey,
        /// The name.
        announcement: Announcement,
    },
    /// Tell the application.
    Event(GroupEvent),
}

/// What a member holds of an origin, beside its window.
#[derive(Default)]
struct Origin {
    /// Its key, decompressed once.
    key: Option<Key>,
    /// The newest credential it sent.
    credential: Option<Arc<[u8]>>,
    /// The judge's remembered answer.
    verdict: Option<Verdict>,
    /// The neighbours' slots its credential went to.
    sent: u16,
}

/// A message checked, held while the judge holds its origin.
struct Held {
    /// The message.
    message: Arc<Signed>,
    /// The neighbour it came from.
    from: MemberKey,
}

/// The bytes a held message is charged.
fn held_size(message: &Signed) -> usize {
    message.body.len() + message.content.as_ref().map_or(0, |content| content.as_bytes().len()) + 160
}

/// The name of a selector in an origin's tree, when it is a name rather than a content.
fn name_of(origin: MemberKey, selector: &Selector) -> (Option<Name>, Option<Arc<[u8]>>) {
    match selector {
        Selector::Name { incarnation, sequence } => {
            (Some(Name { origin, incarnation: *incarnation, sequence: *sequence }), None)
        }
        Selector::Content(content) => (None, Some(content.shared())),
    }
}

/// A group's messages.
pub(crate) struct Messages {
    /// The group.
    group: GroupId,
    /// The member's own key.
    own: MemberKey,
    /// The member's incarnation.
    incarnation: u64,
    /// The last sequence it published.
    sequence: u64,
    /// The group's limits.
    limits: Limits,
    /// The member's own credential.
    credential: Option<Arc<[u8]>>,
    /// The neighbours' slots it went to.
    sent: u16,
    /// Each origin's window.
    windows: Windows,
    /// What is held of each origin beside its window, within the bound of origins.
    origins: BTreeMap<MemberKey, Origin>,
    /// The bytes of the credentials held.
    credential_bytes: usize,
    /// The messages the judge holds, oldest first.
    held: VecDeque<Held>,
    /// Their bytes.
    held_bytes: usize,
    /// The content names applied, oldest first.
    contents: VecDeque<Content>,
    /// The same, to look up.
    remembered: BTreeSet<Content>,
    /// The trees, waits and bodies kept.
    tree: Tree,
    /// The application's judge.
    judge: Box<dyn Judge>,
    /// What was refused.
    refusals: Refusals,
}

impl Messages {
    /// The messages of a group the member `own` joined, in its incarnation, with its credential,
    /// limits and judge, all validated already.
    pub(crate) fn new(
        group: GroupId,
        own: MemberKey,
        incarnation: u64,
        credential: Option<&[u8]>,
        limits: Limits,
        judge: Box<dyn Judge>,
    ) -> Messages {
        Messages {
            group,
            own,
            incarnation,
            sequence: 0,
            limits,
            credential: credential.map(Arc::from),
            sent: 0,
            windows: Windows::new(own, limits.origins),
            origins: BTreeMap::new(),
            credential_bytes: 0,
            held: VecDeque::new(),
            held_bytes: 0,
            contents: VecDeque::new(),
            remembered: BTreeSet::new(),
            tree: Tree::new(limits),
            judge,
            refusals: Refusals::default(),
        }
    }

    /// Counts a window's refusal.
    fn count(&mut self, refusal: window::Refusal) {
        let count = match refusal {
            window::Refusal::Earlier => &mut self.refusals.earlier,
            window::Refusal::Repeated => &mut self.refusals.repeated,
            window::Refusal::Late => &mut self.refusals.late,
            window::Refusal::Own => &mut self.refusals.own,
            window::Refusal::OriginsFull => &mut self.refusals.origins,
        };
        *count += 1;
    }

    /// The entry of an origin, made when there is room for it.
    fn entry(&mut self, origin: MemberKey) -> Option<&mut Origin> {
        if !self.origins.contains_key(&origin) && self.origins.len() >= self.limits.origins {
            return None;
        }
        Some(self.origins.entry(origin).or_default())
    }

    /// The judge's answer about an origin: the remembered one, or asked now with its credential.
    fn verdict(&mut self, origin: MemberKey) -> Verdict {
        let Some(entry) = self.origins.get_mut(&origin) else {
            return self.judge.judge(&origin, None);
        };
        if let Some(verdict) = entry.verdict {
            return verdict;
        }
        let verdict = self.judge.judge(&origin, entry.credential.as_deref());
        entry.verdict = Some(verdict);
        verdict
    }

    /// Sends an origin's credential to a neighbour before the first of its bodies there, once.
    fn credential_to(&mut self, to: MemberKey, origin: MemberKey, out: &mut Vec<Out>) {
        let Some(slot) = self.tree.slot(to) else {
            return;
        };
        let (credential, sent) = if origin == self.own {
            (self.credential.as_ref(), &mut self.sent)
        } else {
            match self.origins.get_mut(&origin) {
                Some(entry) => (entry.credential.as_ref(), &mut entry.sent),
                None => return,
            }
        };
        let Some(credential) = credential else {
            return;
        };
        if *sent & (1 << slot) == 0 {
            *sent |= 1 << slot;
            out.push(Out::Send { to, message: Message::Credential { origin, credential: Arc::clone(credential) } });
        }
    }

    /// Turns what the tree asked for into what the group sends and tells, with the prunes owed.
    fn forward(&mut self, actions: Vec<Action>, out: &mut Vec<Out>) {
        let owed = self.tree.owed();
        for action in actions.into_iter().chain(owed) {
            match action {
                Action::Body { to, message } => {
                    self.credential_to(to, message.origin, out);
                    out.push(Out::Send { to, message: Message::Signed((*message).clone()) });
                }
                Action::Name { to, announcement } => out.push(Out::Name { to, announcement }),
                Action::Want { to, origin, selector, graft } => {
                    out.push(Out::Send { to, message: Message::Want { origin, selector, graft } });
                }
                Action::Prune { to, origin } => out.push(Out::Send { to, message: Message::Prune { origin } }),
                Action::Gone { to, origin, selector } => out.push(Out::Send { to, message: Message::Gone { origin, selector } }),
                Action::Lost { origin, selector } => {
                    let (name, content) = name_of(origin, &selector);
                    out.push(Out::Event(GroupEvent::Lost { origin, name, content }));
                }
                Action::Refused(tree::Refusal::Waits) => self.refusals.waits += 1,
                Action::Refused(tree::Refusal::Trees) => self.refusals.trees += 1,
            }
        }
    }

    /// Remembers a content name applied, the oldest forgotten past the bound.
    fn remember(&mut self, content: Content) {
        if self.limits.contents == 0 || !self.remembered.insert(content.clone()) {
            return;
        }
        self.contents.push_back(content);
        while self.contents.len() > self.limits.contents {
            if let Some(oldest) = self.contents.pop_front() {
                self.remembered.remove(&oldest);
            }
        }
    }

    /// Applies a message checked and taken by the judge: its window marked, its content
    /// remembered, the application told, and the tree carrying it on. A content applied already is
    /// marked and goes no further (research R13).
    fn apply(&mut self, message: Arc<Signed>, from: Option<MemberKey>, now: u64, out: &mut Vec<Out>) {
        let origin = message.origin;
        if self.windows.mark(origin, message.incarnation, message.sequence).is_err() {
            return;
        }
        let selector = selector_of(&message);
        if let Some(content) = &message.content {
            if self.remembered.contains(content) {
                self.tree.unaccepted(origin, &selector);
                let owed = self.tree.owed();
                return self.forward(owed, out);
            }
            self.remember(content.clone());
        }
        let name = Name { origin, incarnation: message.incarnation, sequence: message.sequence };
        let content = message.content.as_ref().map(Content::shared);
        let body = Arc::clone(&message.body);
        out.push(Out::Event(GroupEvent::Message { origin, name, content, body }));
        let actions = self.tree.accepted(from, message, now);
        self.forward(actions, out);
    }

    /// Holds a message checked whose origin the judge holds, the oldest dropped past the bound.
    fn hold(&mut self, message: Arc<Signed>, from: MemberKey) {
        let same = |held: &Held| {
            held.message.origin == message.origin
                && held.message.incarnation == message.incarnation
                && held.message.sequence == message.sequence
        };
        if self.held.iter().any(same) {
            return;
        }
        self.held_bytes += held_size(&message);
        self.held.push_back(Held { message, from });
        while self.held.len() > self.limits.held || self.held_bytes > self.limits.held_bytes {
            let Some(oldest) = self.held.pop_front() else {
                break;
            };
            self.held_bytes -= held_size(&oldest.message);
            self.refusals.held_dropped += 1;
        }
    }

    /// Judges again the messages held — of one origin, or of all —: each taken, dropped or held
    /// again, in the order they came.
    fn release(&mut self, only: Option<MemberKey>, now: u64, out: &mut Vec<Out>) {
        let held = core::mem::take(&mut self.held);
        self.held_bytes = 0;
        for Held { message, from } in held {
            let origin = message.origin;
            if only.is_some_and(|only| only != origin) {
                self.held_bytes += held_size(&message);
                self.held.push_back(Held { message, from });
                continue;
            }
            match self.verdict(origin) {
                Verdict::Member => match self.windows.check(origin, message.incarnation, message.sequence) {
                    Ok(()) => self.apply(message, Some(from), now, out),
                    Err(refusal) => self.count(refusal),
                },
                Verdict::NotMember => {
                    self.refusals.not_member += 1;
                    self.tree.unaccepted(origin, &selector_of(&message));
                }
                Verdict::Hold => {
                    self.held_bytes += held_size(&message);
                    self.held.push_back(Held { message, from });
                }
            }
        }
        let owed = self.tree.owed();
        self.forward(owed, out);
    }

    /// A message a member published reached this one from a neighbour: the window first, so a
    /// repeat costs no check; then the signature; then the judge; and only then is it marked
    /// (research R2, R3, R5).
    fn signed(&mut self, from: MemberKey, message: Signed, now: u64, out: &mut Vec<Out>) {
        let origin = message.origin;
        let selector = selector_of(&message);
        if let Err(refusal) = self.windows.check(origin, message.incarnation, message.sequence) {
            self.count(refusal);
            self.tree.duplicate(origin, &selector);
            if refusal == window::Refusal::Repeated {
                let actions = self.tree.repeated(from, origin);
                self.forward(actions, out);
            }
            return;
        }
        let content = message.content.as_ref();
        let bytes = wire::signed_bytes(self.group, origin, message.incarnation, message.sequence, content, &message.body);
        let held = self.origins.get(&origin).and_then(|entry| entry.key.as_ref());
        let fresh = if held.is_some() { None } else { Key::new(&origin) };
        if !held.or(fresh.as_ref()).is_some_and(|key| key.checks(&bytes, &message.signature)) {
            self.refusals.signature += 1;
            return;
        }
        let Some(entry) = self.entry(origin) else {
            self.refusals.origins += 1;
            return;
        };
        if entry.key.is_none() {
            entry.key = fresh;
        }
        let message = Arc::new(message);
        match self.verdict(origin) {
            Verdict::Member => self.apply(message, Some(from), now, out),
            Verdict::NotMember => {
                self.refusals.not_member += 1;
                self.tree.unaccepted(origin, &selector);
                let owed = self.tree.owed();
                self.forward(owed, out);
            }
            Verdict::Hold => {
                self.tree.settled(origin, &selector);
                self.hold(message, from);
                let owed = self.tree.owed();
                self.forward(owed, out);
            }
        }
    }

    /// An origin's credential reached this member from a neighbour: kept within the bound, the
    /// origin judged again when it differs from the one held (research R6).
    fn credential(&mut self, origin: MemberKey, credential: Arc<[u8]>, now: u64, out: &mut Vec<Out>) {
        if origin == self.own {
            return;
        }
        let (bytes, limit) = (self.credential_bytes, self.limits.credentials_bytes);
        let Some(entry) = self.entry(origin) else {
            self.refusals.origins += 1;
            return;
        };
        if entry.credential.as_deref() == Some(&credential[..]) {
            return;
        }
        let held = entry.credential.as_ref().map_or(0, |held| held.len());
        let after = bytes - held + credential.len();
        if after > limit {
            self.refusals.credentials += 1;
            return;
        }
        entry.credential = Some(credential);
        entry.verdict = None;
        entry.sent = 0;
        self.credential_bytes = after;
        self.release(Some(origin), now, out);
    }

    /// A message of this domain arrived from a member on one of the group's links: one from a member
    /// that is not a neighbour is dropped and counted.
    pub(crate) fn received(&mut self, from: MemberKey, message: Message, now: u64, out: &mut Vec<Out>) {
        if !self.tree.is_neighbour(from) {
            self.refusals.not_neighbour += 1;
            return;
        }
        match message {
            Message::Credential { origin, credential } => self.credential(origin, credential, now, out),
            Message::Signed(message) => self.signed(from, message, now, out),
            Message::Names(names) => {
                let Messages { tree, windows, remembered, origins, own, .. } = self;
                let own = *own;
                let known = |origin: MemberKey| {
                    origin != own && origins.get(&origin).is_none_or(|entry| entry.verdict != Some(Verdict::NotMember))
                };
                let applied = |origin: MemberKey, selector: &Selector| match selector {
                    Selector::Name { incarnation, sequence } => windows.covers(origin, *incarnation, *sequence, *sequence),
                    Selector::Content(content) => remembered.contains(content),
                };
                let actions = tree.announced(from, &names, known, applied, now);
                self.forward(actions, out);
            }
            Message::Want { origin, selector, graft } => {
                let actions = self.tree.wanted(from, origin, &selector, graft, now);
                self.forward(actions, out);
            }
            Message::Prune { origin } => self.tree.pruned(from, origin),
            Message::Gone { origin, selector } => {
                let actions = self.tree.gone(from, origin, &selector, now);
                self.forward(actions, out);
            }
            Message::Direct(body) => out.push(Out::Event(GroupEvent::Direct { from, body })),
            _ => {}
        }
    }

    /// The member publishes a body, with a content name when given: signed, named, applied by
    /// none but carried to every member (`specs/003-messages` FR-001, FR-002, FR-010).
    pub(crate) fn publish<S: Signer + ?Sized>(
        &mut self,
        signer: &S,
        body: Vec<u8>,
        content: Option<Vec<u8>>,
        now: u64,
        out: &mut Vec<Out>,
    ) -> Result<Name, PublishError> {
        if body.len() > MAX_BODY {
            return Err(PublishError::TooLarge { size: body.len(), limit: MAX_BODY });
        }
        let content = match content {
            Some(bytes) => Some(Content::new(&bytes).ok_or(PublishError::Content { size: bytes.len(), limit: MAX_CONTENT })?),
            None => None,
        };
        let sequence = self.sequence.checked_add(1).ok_or(PublishError::Exhausted { incarnation: self.incarnation })?;
        let bytes = wire::signed_bytes(self.group, self.own, self.incarnation, sequence, content.as_ref(), &body);
        let signature = signer.sign(&bytes);
        self.sequence = sequence;
        if let Some(content) = &content {
            self.remember(content.clone());
        }
        let message = Signed { origin: self.own, incarnation: self.incarnation, sequence, content, body: Arc::from(body), signature };
        let actions = self.tree.accepted(None, Arc::new(message), now);
        self.forward(actions, out);
        Ok(Name { origin: self.own, incarnation: self.incarnation, sequence })
    }

    /// The member sends a body to one neighbour alone (`specs/003-messages` FR-014).
    pub(crate) fn send(&mut self, to: MemberKey, body: Vec<u8>, out: &mut Vec<Out>) -> Result<(), SendToError> {
        if body.len() > MAX_BODY {
            return Err(SendToError::TooLarge { size: body.len(), limit: MAX_BODY });
        }
        if !self.tree.is_neighbour(to) {
            return Err(SendToError::NotNeighbour { member: to });
        }
        if !self.tree.is_up(to) {
            return Err(SendToError::Closed { member: to });
        }
        out.push(Out::Send { to, message: Message::Direct(Arc::from(body)) });
        Ok(())
    }

    /// The member's own credential changes: sent again to each neighbour before its next message.
    pub(crate) fn set_credential(&mut self, credential: Option<Vec<u8>>) -> Result<(), ConfigError> {
        if let Some(credential) = &credential {
            check_credential(credential)?;
        }
        self.credential = credential.map(Arc::from);
        self.sent = 0;
        Ok(())
    }

    /// The application's judge changed: every origin is judged again, and the held messages with
    /// them.
    pub(crate) fn judge_again(&mut self, now: u64, out: &mut Vec<Out>) {
        for entry in self.origins.values_mut() {
            entry.verdict = None;
        }
        self.release(None, now, out);
    }

    /// A neighbour taken by the views, on `link`.
    pub(crate) fn taken(&mut self, peer: MemberKey, link: LinkId) {
        let moved = self.tree.link(peer).is_some_and(|held| held != link);
        self.tree.joined(peer, link);
        if moved
            && let Some(slot) = self.tree.slot(peer)
        {
            self.clear(slot);
        }
    }

    /// Forgets that credentials went to a neighbour slot.
    fn clear(&mut self, slot: u8) {
        self.sent &= !(1 << slot);
        for entry in self.origins.values_mut() {
            entry.sent &= !(1 << slot);
        }
    }

    /// A neighbour dropped by the views.
    pub(crate) fn left(&mut self, peer: MemberKey) {
        if let Some(slot) = self.tree.left(peer) {
            self.clear(slot);
        }
    }

    /// A link closed: the waits that depended on it are asked of others at once.
    pub(crate) fn uncarried(&mut self, link: LinkId, now: u64, out: &mut Vec<Out>) {
        let actions = self.tree.uncarried(link, now);
        self.forward(actions, out);
    }

    /// A link's round-trip time.
    pub(crate) fn measured(&mut self, link: LinkId, ms: u64) {
        if let Some(peer) = self.tree.carried_by(link) {
            self.tree.measured(peer, ms);
        }
    }

    /// A link's class of path.
    pub(crate) fn classed(&mut self, link: LinkId, class: PathClass) {
        if let Some(peer) = self.tree.carried_by(link) {
            self.tree.classed(peer, class);
        }
    }

    /// A neighbour showed its incarnation, in the hop pair of a message (research R7).
    pub(crate) fn born(&mut self, peer: MemberKey, incarnation: u64) {
        self.tree.born(peer, incarnation);
    }

    /// The group's one timer fired: the waits past their deadline ask on, or are lost.
    pub(crate) fn due(&mut self, now: u64, out: &mut Vec<Out>) {
        let actions = self.tree.due(now);
        self.forward(actions, out);
    }

    /// Asks the waits that waited for room on a neighbour whose requests in flight went down
    /// (003 FR-011).
    pub(crate) fn unstall(&mut self, now: u64, out: &mut Vec<Out>) {
        let actions = self.tree.unstall(now);
        self.forward(actions, out);
    }

    /// The earliest deadline of the waits.
    pub(crate) fn wake(&self) -> Option<u64> {
        self.tree.wake()
    }

    /// The neighbours the trees hold, with their links.
    pub(crate) fn neighbours(&self) -> Vec<(MemberKey, LinkId)> {
        self.tree.neighbours()
    }

    /// The link that carries a neighbour.
    pub(crate) fn link(&self, peer: MemberKey) -> Option<LinkId> {
        self.tree.link(peer)
    }

    /// What was refused.
    pub(crate) fn refusals(&self) -> Refusals {
        self.refusals
    }
}

/// Refuses a credential that is empty or over the bound, naming it.
pub(crate) fn check_credential(credential: &[u8]) -> Result<(), ConfigError> {
    if credential.is_empty() || credential.len() > MAX_CREDENTIAL {
        return Err(ConfigError { option: "credential", value: credential.len() as u64, range: "1 to 16384 bytes" });
    }
    Ok(())
}

#[cfg(test)]
mod tests;

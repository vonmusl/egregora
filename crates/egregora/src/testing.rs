//! A bench for the unit tests: one member's [`Router`], whose peers the test plays by hand — it
//! opens their links, sends their exact bytes, fires timers — and whose actions it reads back.

use crate::contract::{Action, Address, Capabilities, CloseReason, GroupId, LinkEvent, LinkId, Member, MemberKey, TimerKind};
use crate::core::{Config, GroupEvent, Input, Router, Views};
use crate::random::Seeded;
use crate::wire::{self, Message};

/// The group of the bench.
pub(crate) const GROUP: GroupId = GroupId([7; 32]);

/// The key of test member `n`; the bench's own member is 100.
pub(crate) fn key(n: u8) -> MemberKey {
    MemberKey([n; 32])
}

/// Test member `n`, reached at `m<n>`.
pub(crate) fn member(n: u8) -> Member {
    Member { key: key(n), address: Address::new(format!("m{n}").into_bytes()).unwrap() }
}

/// One member's router, with the time, the draws and the actions it asked for.
pub(crate) struct Bench {
    pub(crate) router: Router,
    pub(crate) now: u64,
    random: Seeded,
    next_link: u64,
}

impl Bench {
    /// Member 100 over every capability but the round-trip time, in no group yet.
    pub(crate) fn new() -> Bench {
        let capabilities = Capabilities { rtt: false, ..Capabilities::all() };
        Bench { router: Router::new(member(100), capabilities).unwrap(), now: 0, random: Seeded::new(5), next_link: 0 }
    }

    /// A bench in the group, with `config` changed as the test needs.
    pub(crate) fn joined(change: impl FnOnce(&mut Config)) -> Bench {
        let mut bench = Bench::new();
        let mut config = Config::new(GROUP);
        change(&mut config);
        bench.router.join(0, &mut bench.random, config).unwrap();
        bench
    }

    /// Feeds one input.
    pub(crate) fn input(&mut self, input: Input) {
        self.router.handle(self.now, &mut self.random, input);
    }

    /// The actions asked for since the last call.
    pub(crate) fn take(&mut self) -> Vec<Action> {
        self.router.take_actions()
    }

    /// Opens a link — dialed by the bench or not — to a peer, as the adapter would report it.
    pub(crate) fn open(&mut self, peer: Option<MemberKey>, address: &Address, dialed: bool) -> LinkId {
        self.next_link += 1;
        let link = LinkId(self.next_link);
        self.input(Input::Link(LinkEvent::Opened { link, peer, address: address.clone(), dialed }));
        link
    }

    /// Delivers bytes on a link.
    pub(crate) fn bytes(&mut self, link: LinkId, bytes: Vec<u8>) {
        self.input(Input::Link(LinkEvent::Message { link, bytes }));
    }

    /// Delivers the peer's message on a link, under version 1.
    pub(crate) fn send(&mut self, link: LinkId, message: Message) {
        self.bytes(link, wire::encode(&message, 1));
    }

    /// Delivers the peer's hello for a group.
    pub(crate) fn hello(&mut self, link: LinkId, group: GroupId) {
        self.send(link, Message::Hello { group, versions: vec![1] });
    }

    /// The adapter reports a link closed.
    pub(crate) fn closed(&mut self, link: LinkId, reason: CloseReason) {
        self.input(Input::Link(LinkEvent::Closed { link, reason }));
    }

    /// A dial failed.
    pub(crate) fn dial_failed(&mut self, address: &Address) {
        let event = LinkEvent::DialFailed { address: address.clone(), cause: "refused".to_string() };
        self.input(Input::Link(event));
    }

    /// Fires a timer at the current time.
    pub(crate) fn fire(&mut self, what: TimerKind) {
        self.input(Input::Timer(what));
    }

    /// Member `n` dials the bench and agrees the hellos: the link, and the actions it caused.
    pub(crate) fn inbound(&mut self, n: u8) -> LinkId {
        let link = self.open(Some(key(n)), &member(n).address, false);
        self.hello(link, GROUP);
        link
    }

    /// Member `n` becomes a neighbour: it dials, agrees the hellos, and asks with high priority.
    pub(crate) fn neighbour(&mut self, n: u8) -> LinkId {
        let link = self.inbound(n);
        self.send(link, Message::Neighbour { high: true });
        link
    }

    /// The bench's views.
    pub(crate) fn views(&self) -> Views {
        self.router.views(GROUP).unwrap()
    }

    /// The neighbours' keys.
    pub(crate) fn active(&self) -> Vec<MemberKey> {
        self.views().active.iter().map(|m| m.key).collect()
    }

    /// The reserve's keys.
    pub(crate) fn reserve(&self) -> Vec<MemberKey> {
        self.views().reserve.iter().map(|m| m.key).collect()
    }
}

/// The links closed in `actions`, with their reasons.
pub(crate) fn closes(actions: &[Action]) -> Vec<(LinkId, CloseReason)> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Close { link, reason } => Some((*link, reason.clone())),
            _ => None,
        })
        .collect()
}

/// The messages sent on a link in `actions`, decoded.
pub(crate) fn sent(actions: &[Action], on: LinkId) -> Vec<Message> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Send { link, bytes } if *link == on => Some(wire::decode(bytes).unwrap().0),
            _ => None,
        })
        .collect()
}

/// Every message sent in `actions`, with its link.
pub(crate) fn sent_all(actions: &[Action]) -> Vec<(LinkId, Message)> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Send { link, bytes } => Some((*link, wire::decode(bytes).unwrap().0)),
            _ => None,
        })
        .collect()
}

/// The addresses dialed in `actions`.
pub(crate) fn dials(actions: &[Action]) -> Vec<Address> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Dial(address) => Some(address.clone()),
            _ => None,
        })
        .collect()
}

/// The timers set in `actions`.
pub(crate) fn timers(actions: &[Action]) -> Vec<(u64, TimerKind)> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Timer { at, what } => Some((*at, *what)),
            _ => None,
        })
        .collect()
}

/// The events told in `actions`.
pub(crate) fn events(actions: &[Action]) -> Vec<GroupEvent> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Event { event, .. } => Some(event.clone()),
            _ => None,
        })
        .collect()
}

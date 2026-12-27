//! The driver on tokio (feature `tokio`; `specs/001-links` FR-001, FR-002, FR-004, FR-013;
//! research R6).
//!
//! One task per host owns the core — a [`Router`] holding every group the host joined —, reads
//! the adapter's events from a bounded channel of [`EVENTS`], fires the timers the core set, and
//! carries out its actions over the [`Adapter`]. A full channel makes the adapter wait, so a burst
//! slows the network layer rather than growing a queue. The application holds a [`Host`] and one
//! [`Group`] per group; each call is a message to the task, and every subscription is fed from it,
//! so nothing slips between the views a subscription starts with and the changes after.

use std::collections::BTreeMap;
use std::time::Duration;

use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;

use crate::contract::{Action, Adapter, CloseReason, GroupId, LinkEvent, Member, StartError};
use crate::core::{Config, Counts, GroupEvent, Input, JoinError, Router};
use crate::random::Random;

/// The adapter's events the driver holds before the adapter waits (`specs/001-links`, research
/// R6).
pub const EVENTS: usize = 128;

/// The events a subscriber may fall behind before it is dropped.
pub const SUBSCRIBER_QUEUE: usize = 1_024;

/// The calls the application may have on their way to the task at once.
const CALLS: usize = 64;

/// The host's task has stopped: its adapter stopped, or every handle to it was dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the host stopped")]
pub struct Stopped;

/// The adapter's half of the bounded channel of its events.
#[derive(Clone)]
pub struct Events {
    sender: mpsc::Sender<LinkEvent>,
}

impl Events {
    /// Reports what happened on a link, waiting while the driver is [`EVENTS`] behind.
    pub async fn report(&self, event: LinkEvent) -> Result<(), Stopped> {
        self.sender.send(event).await.map_err(|_| Stopped)
    }
}

/// The driver's half of the channel, given to [`Host::start`].
pub struct EventsReceiver {
    receiver: mpsc::Receiver<LinkEvent>,
}

#[cfg(test)]
impl EventsReceiver {
    /// The next event the adapter reported, for the tests that read an adapter's events themselves.
    pub(crate) async fn next(&mut self) -> Option<LinkEvent> {
        self.receiver.recv().await
    }
}

/// A bounded channel of [`EVENTS`] for an adapter's events: the adapter keeps the first half, the
/// driver takes the second. Dropping every [`Events`] tells the driver the adapter stopped.
pub fn events() -> (Events, EventsReceiver) {
    let (sender, receiver) = mpsc::channel(EVENTS);
    (Events { sender }, EventsReceiver { receiver })
}

/// Why leaving a group failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LeaveError {
    /// The host does not belong to the group.
    #[error("leave refused: this member does not belong to the group {group}")]
    NotJoined {
        /// The group.
        group: GroupId,
    },
    /// The host stopped.
    #[error("leave failed: {0}")]
    Stopped(#[from] Stopped),
}

/// Why a subscription could not start.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SubscribeError {
    /// The host does not belong to the group.
    #[error("subscribe refused: this member does not belong to the group {group}")]
    NotJoined {
        /// The group.
        group: GroupId,
    },
    /// The host stopped.
    #[error("subscribe failed: {0}")]
    Stopped(#[from] Stopped),
}

/// A call from the application to the host's task.
enum Call {
    Join { config: Config, reply: oneshot::Sender<Result<(), JoinError>> },
    Contacts { group: GroupId, members: Vec<Member>, reply: oneshot::Sender<Result<(), JoinError>> },
    Leave { group: GroupId, reply: oneshot::Sender<Result<(), JoinError>> },
    Subscribe { group: GroupId, reply: oneshot::Sender<Result<Subscription, SubscribeError>> },
    Counts { group: GroupId, reply: oneshot::Sender<Option<Counts>> },
}

/// What a group tells its subscriber, in order: both views whole first, then each change.
pub struct Subscription {
    events: mpsc::Receiver<GroupEvent>,
}

impl Subscription {
    /// The next event; `None` once the group is left, the host stopped, or this subscriber fell
    /// [`SUBSCRIBER_QUEUE`] events behind and was dropped.
    pub async fn next(&mut self) -> Option<GroupEvent> {
        self.events.recv().await
    }
}

/// The task's state: the core, the adapter, the draws, the timers and the subscribers.
struct Driver<A: Adapter, R: Random> {
    router: Router,
    adapter: A,
    random: R,
    start: Instant,
    timers: BTreeMap<(u64, u64), crate::contract::TimerKind>,
    order: u64,
    subscribers: BTreeMap<GroupId, Vec<mpsc::Sender<GroupEvent>>>,
}

impl<A: Adapter, R: Random> Driver<A, R> {
    /// The core's time: monotonic milliseconds since the host started.
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// Hands an event to every subscriber of its group, dropping one that fell too far behind or
    /// went away.
    fn publish(&mut self, group: GroupId, event: GroupEvent) {
        if let Some(subscribers) = self.subscribers.get_mut(&group) {
            subscribers.retain(|subscriber| subscriber.try_send(event.clone()).is_ok());
        }
    }

    /// Carries out every action the core asked for, until it asks for none: a message the adapter
    /// cannot send closes its link, which the core hears of at once.
    fn carry_out(&mut self) {
        loop {
            let actions = self.router.take_actions();
            if actions.is_empty() {
                return;
            }
            for action in actions {
                match action {
                    Action::Dial(address) => self.adapter.dial(&address),
                    Action::Send { link, bytes } => {
                        if let Err(error) = self.adapter.send(link, bytes) {
                            let event = LinkEvent::Closed { link, reason: CloseReason::Network(error.cause) };
                            let now = self.now();
                            self.router.handle(now, &mut self.random, Input::Link(event));
                        }
                    }
                    Action::Close { link, reason } => self.adapter.close(link, &reason),
                    Action::Timer { at, what } => {
                        self.order += 1;
                        self.timers.insert((at, self.order), what);
                    }
                    Action::Event { group, event } => self.publish(group, event),
                }
            }
        }
    }

    /// Fires every timer whose instant has come.
    fn fire_due(&mut self) {
        let now = self.now();
        while let Some(entry) = self.timers.first_entry() {
            if entry.key().0 > now {
                return;
            }
            let what = entry.remove();
            self.router.handle(now, &mut self.random, Input::Timer(what));
        }
    }

    /// Starts a subscription: both views whole, then every change, in the task's own order.
    fn subscribe(&mut self, group: GroupId) -> Result<Subscription, SubscribeError> {
        let views = self.router.views(group).ok_or(SubscribeError::NotJoined { group })?;
        let (sender, receiver) = mpsc::channel(SUBSCRIBER_QUEUE);
        let _ = sender.try_send(GroupEvent::Views(views));
        self.subscribers.entry(group).or_default().push(sender);
        Ok(Subscription { events: receiver })
    }

    /// Answers one call of the application's.
    fn call(&mut self, call: Call) {
        let now = self.now();
        match call {
            Call::Join { config, reply } => {
                let _ = reply.send(self.router.join(now, &mut self.random, config));
            }
            Call::Contacts { group, members, reply } => {
                let _ = reply.send(self.router.contacts(now, &mut self.random, group, members));
            }
            Call::Leave { group, reply } => {
                let left = self.router.leave(now, &mut self.random, group);
                self.subscribers.remove(&group);
                let _ = reply.send(left);
            }
            Call::Subscribe { group, reply } => {
                let _ = reply.send(self.subscribe(group));
            }
            Call::Counts { group, reply } => {
                let _ = reply.send(self.router.counts(group));
            }
        }
    }

    /// Leaves every group, as a host whose handles were all dropped does.
    fn leave_all(&mut self) {
        let now = self.now();
        for group in self.router.groups() {
            let _ = self.router.leave(now, &mut self.random, group);
        }
        self.subscribers.clear();
    }
}

/// Sleeps until the next timer's instant, or for ever when no timer is set.
async fn until(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline).await,
        None => std::future::pending().await,
    }
}

/// The host's task: the adapter's events, the application's calls and the timers, one at a time,
/// each followed by the actions it caused.
async fn run<A: Adapter, R: Random>(mut driver: Driver<A, R>, mut events: mpsc::Receiver<LinkEvent>, mut calls: mpsc::Receiver<Call>) {
    loop {
        let next = driver.timers.first_key_value().map(|((at, _), _)| driver.start + Duration::from_millis(*at));
        tokio::select! {
            event = events.recv() => match event {
                Some(event) => {
                    let now = driver.now();
                    driver.router.handle(now, &mut driver.random, Input::Link(event));
                }
                None => {
                    let now = driver.now();
                    driver.router.stopped(now, &mut driver.random);
                    driver.carry_out();
                    return;
                }
            },
            call = calls.recv() => match call {
                Some(call) => driver.call(call),
                None => {
                    driver.leave_all();
                    driver.carry_out();
                    return;
                }
            },
            () = until(next) => driver.fire_due(),
        }
        driver.carry_out();
    }
}

/// A member over one adapter, in any number of groups (001 FR-013).
pub struct Host {
    calls: mpsc::Sender<Call>,
}

impl Host {
    /// Starts the host's task on the current tokio runtime, over an adapter whose capabilities
    /// meet the contract — refused, naming each missing one, when they do not (001 FR-002).
    pub fn start(adapter: impl Adapter, events: EventsReceiver, random: impl Random) -> Result<Host, StartError> {
        let runtime = tokio::runtime::Handle::try_current().map_err(|_| StartError::NoRuntime)?;
        let router = Router::new(adapter.local(), adapter.capabilities())?;
        let (calls, receiver) = mpsc::channel(CALLS);
        let driver = Driver {
            router,
            adapter,
            random,
            start: Instant::now(),
            timers: BTreeMap::new(),
            order: 0,
            subscribers: BTreeMap::new(),
        };
        runtime.spawn(run(driver, events.receiver, receiver));
        Ok(Host { calls })
    }

    /// Joins a group, validating its configuration whole first (002 FR-010).
    pub async fn join(&self, config: Config) -> Result<Group, JoinError> {
        let group = config.group;
        let (reply, answer) = oneshot::channel();
        self.calls.send(Call::Join { config, reply }).await.map_err(|_| JoinError::Stopped)?;
        answer.await.map_err(|_| JoinError::Stopped)??;
        Ok(Group { id: group, calls: self.calls.clone() })
    }
}

/// One group the host joined.
pub struct Group {
    id: GroupId,
    calls: mpsc::Sender<Call>,
}

impl Group {
    /// The group's identifier.
    pub fn id(&self) -> GroupId {
        self.id
    }

    /// Subscribes to the views: both whole first, then each change as it happens (002 FR-009).
    pub async fn subscribe(&self) -> Result<Subscription, SubscribeError> {
        let (reply, answer) = oneshot::channel();
        self.calls.send(Call::Subscribe { group: self.id, reply }).await.map_err(|_| Stopped)?;
        answer.await.map_err(|_| Stopped)?
    }

    /// Gives contacts: joined through while the group holds no neighbour, and kept in the reserve.
    pub async fn contacts(&self, members: Vec<Member>) -> Result<(), JoinError> {
        let (reply, answer) = oneshot::channel();
        self.calls.send(Call::Contacts { group: self.id, members, reply }).await.map_err(|_| JoinError::Stopped)?;
        answer.await.map_err(|_| JoinError::Stopped)?
    }

    /// What the group counted: messages dropped above a link's rate, links refused over the limit.
    pub async fn counts(&self) -> Result<Counts, Stopped> {
        let (reply, answer) = oneshot::channel();
        self.calls.send(Call::Counts { group: self.id, reply }).await.map_err(|_| Stopped)?;
        answer.await.map_err(|_| Stopped)?.ok_or(Stopped)
    }

    /// Leaves the group on purpose: a goodbye to each neighbour, every link closed (002 FR-007).
    pub async fn leave(self) -> Result<(), LeaveError> {
        let (reply, answer) = oneshot::channel();
        self.calls.send(Call::Leave { group: self.id, reply }).await.map_err(|_| Stopped)?;
        match answer.await.map_err(|_| Stopped)? {
            Ok(()) => Ok(()),
            Err(JoinError::NotJoined { group }) => Err(LeaveError::NotJoined { group }),
            Err(_) => Err(LeaveError::Stopped(Stopped)),
        }
    }
}

#[cfg(test)]
mod tests;

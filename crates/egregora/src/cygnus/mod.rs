//! cygnus's adapter (feature `cygnus`; `specs/001-links` FR-012; the adapter's research R1 to R13).
//!
//! egregora's default network layer: every link is a cygnus connection of its own, which cygnus proved
//! and admitted before egregora hears of it, carrying one stream — tag 0, opened by the dialing end —
//! of whole messages. A link is named by the key cygnus proved; an address is the key and the IP
//! addresses and ports it is reached at ([`address`]), and a dial prefers what the endpoint's members'
//! table says of the key. The round-trip time and the class of the path are reported at the opening,
//! then on cygnus's path events and with each message received, when they moved.
//!
//! The adapter runs on cygnus's runtime, tokio. Its only waits are where no event exists: the accepting
//! end's for the link's stream, and the closing end's for the peer to close (research R4, R7).

mod address;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, VecDeque};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use cygnus_core::identity::PublicKey;
use cygnus_core::members::{MemoryStore, Store};
use cygnus_core::transport::{Connection, Endpoint, Event, Receiver, Route, Sender, Stream};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

pub use self::address::{Unreadable, VERSION, address};
use crate::contract::{Adapter, Address, Capabilities, CloseReason, LinkEvent, LinkId, Member, MemberKey, PathClass, SendError};
use crate::core::links::HELLO_DEADLINE;
use crate::runtime::Events;

/// The tag of a link's stream, the one stream of its connection (research R1).
const TAG: u8 = 0;

/// The messages that may wait on a link, those being sent included (research R5): a link's burst.
pub const QUEUE: usize = 64;

/// The bytes that may wait on a link, those being sent included (research R5).
pub const QUEUE_BYTES: usize = 256 * 1024;

/// The accepting end's wait for a link's stream, and the closing end's for the peer's close: the
/// hello's deadline (research R4, R7).
const WAIT: Duration = Duration::from_millis(HELLO_DEADLINE);

/// The least move of a link's round-trip time that is reported, in milliseconds: the margin by which
/// iroh switches between two paths of one tier (research R8).
const RTT_MOVE: u64 = 5;

/// The code cygnus closes a link's connection with: egregora's reasons travel as its own messages
/// (research R7).
const CODE: u32 = 0;

/// What the peer's end of a link's stream means, as the closed link's reason.
const ENDED: &str = "the peer ended the link";

/// The protocol the adapter's links run under: one of the two a cygnus endpoint serves (research R2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Protocol {
    /// cygnus's members' protocol, which the endpoint serves when bound with `Options::members` on.
    #[default]
    Members,
    /// The endpoint's own protocol (`Options::alpn`).
    Endpoint,
}

/// Why the adapter refused, or an address did not read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The adapter was made outside a tokio runtime, which its tasks run on.
    #[error("cygnus's adapter refused: no tokio runtime to run its tasks on")]
    NoRuntime,
    /// An address that does not read as one of the adapter's, version 1.
    #[error("an address that does not read as cygnus's adapter's: {why}")]
    Address {
        /// Why, and where.
        why: Unreadable,
    },
}

/// The key and the locators `address` names, or why it does not read as an address of version 1.
pub fn read(address: &Address) -> Result<(MemberKey, Vec<SocketAddr>), Error> {
    address::read(address).map_err(|why| Error::Address { why })
}

/// `mutex`, locked; a panic elsewhere while it was held leaves what it guards whole, for every change
/// under it is one step.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The messages waiting on a link.
#[derive(Default)]
struct Queue {
    /// Those not yet handed to cygnus.
    messages: VecDeque<Vec<u8>>,
    /// How many wait, those being sent included.
    count: usize,
    /// Their bytes.
    bytes: usize,
    /// Whether egregora closed the link: the stream ends after what waits.
    closing: bool,
    /// Whether a message was refused for the queue being full since the link last said it takes
    /// more.
    full: bool,
}

/// What was last reported of a link's path.
#[derive(Default)]
struct Reported {
    /// The round-trip time, in milliseconds.
    rtt: Option<u64>,
    /// The class.
    class: Option<PathClass>,
}

/// One link: a connection cygnus admitted, the key it proved, what waits to be sent.
struct Link {
    /// The connection.
    connection: Connection,
    /// The peer's key, as cygnus proved it.
    peer: MemberKey,
    /// What waits to be sent.
    queue: Mutex<Queue>,
    /// Wakes the writer when something waits, or the link closes.
    wake: Notify,
    /// What was last reported of its path.
    reported: Mutex<Reported>,
    /// Whether it is open: cleared as it leaves the adapter's links, so its tasks stop reporting
    /// without asking the map at every message.
    open: AtomicBool,
}

impl Link {
    /// Whether the link is open.
    fn is_open(&self) -> bool {
        self.open.load(Ordering::Acquire)
    }

    /// Ends the link's writer: after what waits, the stream ends; on a connection already closed, at
    /// once.
    fn stop(&self) {
        locked(&self.queue).closing = true;
        self.wake.notify_one();
    }
}

/// What the adapter and its tasks share.
struct Shared<S: Store> {
    /// The application's endpoint.
    endpoint: Arc<Endpoint<S>>,
    /// The protocol the links run under.
    protocol: Protocol,
    /// The driver's channel.
    events: Events,
    /// The links open, by their names. A link leaves it once, when it closes: whoever takes it out
    /// decides whether egregora hears of the closing.
    links: Mutex<BTreeMap<LinkId, Arc<Link>>>,
    /// The next link's name.
    next: AtomicU64,
}

impl<S: Store> Shared<S> {
    /// The link of `id`, while it is open.
    fn link(&self, id: LinkId) -> Option<Arc<Link>> {
        locked(&self.links).get(&id).cloned()
    }

    /// The link of `id`, taken out of the open links and marked closed, when it was still open: the
    /// one way a link closes, so that egregora hears of a closing at most once.
    fn take(&self, id: LinkId) -> Option<Arc<Link>> {
        let link = locked(&self.links).remove(&id)?;
        link.open.store(false, Ordering::Release);
        Some(link)
    }

    /// Dials `address` (research R3): the key and the locators it names, or none — so that cygnus
    /// finds the record's locators and relay, or the peers its configuration names — when it names
    /// none or the members' table holds a record for the key; then the link's stream, opened.
    async fn dial(self: Arc<Self>, address: Address) {
        let failed = |cause: String| LinkEvent::DialFailed { address: address.clone(), cause };
        let (key, locators) = match read(&address) {
            Ok(read) => read,
            Err(error) => {
                let _ = self.events.report(failed(error.to_string())).await;
                return;
            }
        };
        let key = PublicKey::from_bytes(key.0);
        let locators: &[SocketAddr] = if locators.is_empty() || self.endpoint.members().get(&key).is_ok() { &[] } else { &locators };
        let dialed = match self.protocol {
            Protocol::Members => self.endpoint.dial_members(key, locators).await,
            Protocol::Endpoint => self.endpoint.dial(key, locators).await,
        };
        let connection = match dialed {
            Ok(connection) => connection,
            Err(error) => {
                let _ = self.events.report(failed(error.to_string())).await;
                return;
            }
        };
        match connection.open(TAG).await {
            Ok(stream) => self.open(connection, stream, address, true).await,
            Err(error) => {
                connection.close(CODE);
                let _ = self.events.report(failed(error.to_string())).await;
            }
        }
    }

    /// Takes `connection`, which a peer opened: its link's stream within the wait, else the connection
    /// closed (research R4). Its address is the peer's key and, on a direct path, where it speaks from.
    async fn incoming(self: Arc<Self>, connection: Connection) {
        let stream = match tokio::time::timeout(WAIT, connection.accept()).await {
            Ok(Ok((TAG, stream))) => stream,
            _ => {
                connection.close(CODE);
                return;
            }
        };
        let peer = MemberKey(connection.peer().public_key().to_bytes());
        let address = address(peer, connection.remote().as_slice());
        self.open(connection, stream, address, false).await;
    }

    /// The link of `connection` and its `stream`, named and reported open, its measures reported, its
    /// writer and reader started.
    async fn open(self: Arc<Self>, connection: Connection, stream: Stream, address: Address, dialed: bool) {
        let peer = MemberKey(connection.peer().public_key().to_bytes());
        let link = Arc::new(Link { connection, peer, queue: Mutex::default(), wake: Notify::new(), reported: Mutex::default(), open: AtomicBool::new(true) });
        let id = LinkId(self.next.fetch_add(1, Ordering::Relaxed));
        locked(&self.links).insert(id, Arc::clone(&link));
        if self.events.report(LinkEvent::Opened { link: id, peer: Some(peer), address, dialed }).await.is_err() {
            self.take(id);
            link.connection.close(CODE);
            return;
        }
        self.measure(id, &link).await;
        let (sender, receiver) = stream.split();
        tokio::spawn(Arc::clone(&self).write(id, Arc::clone(&link), sender));
        tokio::spawn(self.read(id, link, receiver));
    }

    /// Sends what waits on the link `id`, every message waiting in one call, until it closes: when
    /// egregora closed it, the stream ends after what waits, and the peer closes the connection once it
    /// reads the end — or this end does, after the wait (research R5, R7). A link that refused a
    /// message for being full says it takes more once its queue drained to half (research R12 of
    /// `specs/003-messages`).
    async fn write(self: Arc<Self>, id: LinkId, link: Arc<Link>, mut sender: Sender) {
        loop {
            let (batch, closing) = {
                let mut queue = locked(&link.queue);
                let batch: Vec<Vec<u8>> = queue.messages.drain(..).collect();
                (batch, queue.closing)
            };
            if !batch.is_empty() {
                let messages: Vec<&[u8]> = batch.iter().map(Vec::as_slice).collect();
                if let Err(error) = sender.send(&messages).await {
                    self.ended(id, &link, error.to_string()).await;
                    return;
                }
                let ready = {
                    let mut queue = locked(&link.queue);
                    queue.count -= batch.len();
                    queue.bytes -= batch.iter().map(Vec::len).sum::<usize>();
                    let drained = queue.count <= QUEUE / 2 && queue.bytes <= QUEUE_BYTES / 2;
                    let ready = queue.full && drained;
                    queue.full &= !drained;
                    ready
                };
                if ready && link.is_open() && self.events.report(LinkEvent::Ready { link: id }).await.is_err() {
                    return;
                }
                continue;
            }
            if closing {
                let _ = sender.finish();
                let _ = tokio::time::timeout(WAIT, link.connection.closed()).await;
                link.connection.close(CODE);
                return;
            }
            link.wake.notified().await;
        }
    }

    /// Reports each message the link `id` receives, while it is open, and its measures with it; the
    /// end of the peer's stream, or a failure, closes it (research R6).
    async fn read(self: Arc<Self>, id: LinkId, link: Arc<Link>, mut receiver: Receiver) {
        loop {
            match receiver.receive().await {
                Ok(Some(bytes)) => {
                    if !link.is_open() || self.events.report(LinkEvent::Message { link: id, bytes }).await.is_err() {
                        return;
                    }
                    self.measure(id, &link).await;
                }
                Ok(None) => return self.ended(id, &link, ENDED.to_owned()).await,
                Err(error) => return self.ended(id, &link, error.to_string()).await,
            }
        }
    }

    /// The link `id` ended for `cause`: its connection closed, and egregora told — unless egregora
    /// closed it first.
    async fn ended(&self, id: LinkId, link: &Link, cause: String) {
        let open = self.take(id).is_some();
        link.connection.close(CODE);
        link.stop();
        if open {
            let _ = self.events.report(LinkEvent::Closed { link: id, reason: CloseReason::Network(cause) }).await;
        }
    }

    /// Reports the class of the link `id`'s path when it changed, and its round-trip time when it moved
    /// by [`RTT_MOVE`] or more, while the link is open (research R8).
    async fn measure(&self, id: LinkId, link: &Link) {
        let rtt = link.connection.rtt().map(|rtt| u64::try_from(rtt.as_millis()).unwrap_or(u64::MAX));
        let class = link.connection.route().map(|route| match route {
            Route::Direct(_) => PathClass::Direct,
            Route::Relay(_) => PathClass::Relayed,
        });
        let (rtt, class) = {
            let mut reported = locked(&link.reported);
            let rtt = rtt.filter(|now| reported.rtt.is_none_or(|last| last.abs_diff(*now) >= RTT_MOVE));
            let class = class.filter(|now| reported.class != Some(*now));
            reported.rtt = rtt.or(reported.rtt);
            reported.class = class.or(reported.class);
            (rtt, class)
        };
        if let Some(class) = class
            && link.is_open()
        {
            let _ = self.events.report(LinkEvent::Path { link: id, class }).await;
        }
        if let Some(ms) = rtt
            && link.is_open()
        {
            let _ = self.events.report(LinkEvent::Rtt { link: id, ms }).await;
        }
    }
}

/// Takes every connection a peer opens on the adapter's protocol, until the endpoint closes.
async fn accept<S: Store>(shared: Arc<Shared<S>>) {
    loop {
        let connection = match shared.protocol {
            Protocol::Members => shared.endpoint.accept_members().await,
            Protocol::Endpoint => shared.endpoint.accept().await,
        };
        let Some(connection) = connection else {
            return;
        };
        tokio::spawn(Arc::clone(&shared).incoming(connection));
    }
}

/// Measures again every link to a peer whose path cygnus says changed (research R8).
async fn follow<S: Store>(shared: Arc<Shared<S>>, mut events: cygnus_core::transport::Events) {
    while let Some(event) = events.next().await {
        let Event::Path { key, .. } = event else {
            continue;
        };
        let peer = MemberKey(key.to_bytes());
        let links: Vec<(LinkId, Arc<Link>)> = locked(&shared.links).iter().filter(|(_, link)| link.peer == peer).map(|(id, link)| (*id, Arc::clone(link))).collect();
        for (id, link) in links {
            shared.measure(id, &link).await;
        }
    }
}

/// The adapter over a cygnus endpoint: every link a connection of its own, admitted by cygnus
/// (`specs/001-links/features/005-cygnus-adapter/contracts/cygnus.md`). One adapter per endpoint and
/// protocol: it takes every connection opened on its protocol. Dropping it closes every link it holds.
pub struct Cygnus<S: Store = MemoryStore> {
    /// What it shares with its tasks.
    shared: Arc<Shared<S>>,
    /// The runtime its tasks run on.
    runtime: tokio::runtime::Handle,
    /// The accepting task and the one following cygnus's events.
    tasks: [JoinHandle<()>; 2],
}

impl<S: Store> Cygnus<S> {
    /// The adapter over `endpoint`, under `protocol`, reporting on `events`; it starts accepting at
    /// once. Refused outside a tokio runtime.
    pub fn new(endpoint: Arc<Endpoint<S>>, protocol: Protocol, events: Events) -> Result<Cygnus<S>, Error> {
        let runtime = tokio::runtime::Handle::try_current().map_err(|_| Error::NoRuntime)?;
        let following = endpoint.events();
        let shared = Arc::new(Shared { endpoint, protocol, events, links: Mutex::default(), next: AtomicU64::new(0) });
        let tasks = [runtime.spawn(accept(Arc::clone(&shared))), runtime.spawn(follow(Arc::clone(&shared), following))];
        Ok(Cygnus { shared, runtime, tasks })
    }
}

impl<S: Store> Drop for Cygnus<S> {
    /// Its tasks stopped, and every link's connection closed.
    fn drop(&mut self) {
        self.tasks.iter().for_each(JoinHandle::abort);
        let links = std::mem::take(&mut *locked(&self.shared.links));
        for link in links.values() {
            link.open.store(false, Ordering::Release);
            link.connection.close(CODE);
            link.stop();
        }
    }
}

impl<S: Store> Adapter for Cygnus<S> {
    /// The five required, the round-trip time, the class of the path, and a link that refused for
    /// being full saying when it takes more.
    fn capabilities(&self) -> Capabilities {
        Capabilities { rtt: true, path_class: true, ready: true, ..Capabilities::required() }
    }

    /// The endpoint's key, and where cygnus knows it is reached now.
    fn local(&self) -> Member {
        let key = MemberKey(self.shared.endpoint.public_key().to_bytes());
        Member { key, address: address(key, &self.shared.endpoint.locators()) }
    }

    /// Dials `address` in a task of its own; the link, or why not, comes back as an event.
    fn dial(&self, address: &Address) {
        self.runtime.spawn(Arc::clone(&self.shared).dial(address.clone()));
    }

    /// Puts `bytes` in the link's queue; refused once the link is closed, and past [`QUEUE`]
    /// messages or [`QUEUE_BYTES`] bytes waiting as full, giving the message back, the link open
    /// (`specs/001-links` FR-016).
    fn send(&self, link: LinkId, bytes: Vec<u8>) -> Result<(), SendError> {
        let Some(open) = self.shared.link(link) else {
            return Err(SendError { link, cause: "the link is closed".to_owned(), full: None });
        };
        {
            let mut queue = locked(&open.queue);
            let cause = if queue.count >= QUEUE {
                Some(format!("{QUEUE} messages already wait to be sent, the most a link holds"))
            } else if queue.bytes + bytes.len() > QUEUE_BYTES {
                Some(format!("{} bytes would wait to be sent, over the {QUEUE_BYTES} a link holds", queue.bytes + bytes.len()))
            } else {
                None
            };
            if let Some(cause) = cause {
                queue.full = true;
                return Err(SendError { link, cause, full: Some(bytes) });
            }
            queue.count += 1;
            queue.bytes += bytes.len();
            queue.messages.push_back(bytes);
        }
        open.wake.notify_one();
        Ok(())
    }

    /// Closes the link after what waits on it; egregora is not told again.
    fn close(&self, link: LinkId, _reason: &CloseReason) {
        let Some(open) = self.shared.take(link) else {
            return;
        };
        open.stop();
    }
}

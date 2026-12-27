//! egregora — an overlay for groups of members, over any network layer.
//!
//! A group's members link to a few others, its neighbours, and keep a reserve of members to replace
//! them; a member joins through contacts, and its join walks the group. egregora reaches a network
//! only through an [`Adapter`] that meets its contract — a proven peer, confidentiality, whole
//! messages in order — and its core does no input or output: the driver on tokio ([`Host`]) and
//! the simulated network ([`Network`]) run the same core. cygnus's adapter — the module `cygnus`, behind
//! the feature of that name, on by default — is the default network layer: every link a connection
//! cygnus proved and admitted.
//!
//! A member says something once and the whole group hears it: each message signed by its origin,
//! checked — its signature, and whether the application's judge takes its origin — before it is
//! applied or passed on, and carried along a tree per origin, its body crossing each link once.
//!
//! This is step 0.2: links, views and messages. See `specs/001-links`, `specs/002-views` and
//! `specs/003-messages`.

#![forbid(unsafe_code)]

extern crate alloc;

pub mod contract;
pub mod core;
#[cfg(feature = "cygnus")]
pub mod cygnus;
pub mod messages;
pub mod random;
#[cfg(feature = "tokio")]
pub mod runtime;
pub mod sim;
#[cfg(test)]
mod testing;
pub mod views;
pub mod wire;

pub use contract::{
    Adapter, Address, AddressError, Capabilities, CloseReason, GroupId, LinkEvent, LinkId, Member, MemberKey, PathClass,
    SendError, StartError,
};
pub use core::{Config, ConfigError, Counts, Dropped, GroupEvent, JoinError, Views};
pub use messages::{Judge, Limits, Name, PublishError, Refusals, SendToError, Signer, Verdict};
#[cfg(feature = "os-random")]
pub use random::OsRandom;
pub use random::{Random, Seeded};
#[cfg(feature = "tokio")]
pub use runtime::{Events, EventsReceiver, Group, Host, LeaveError, Stopped, SubscribeError, Subscription, events};
pub use sim::Network;

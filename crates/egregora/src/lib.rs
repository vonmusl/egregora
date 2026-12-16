//! egregora — an overlay for groups of members, over any network layer.
//!
//! A group's members link to a few others, its neighbours, and keep a reserve of members to replace
//! them; a member joins through contacts, and its join walks the group. egregora reaches a network
//! only through an [`Adapter`] that meets its contract — a proven peer, confidentiality, whole
//! messages in order — and its core does no input or output: the driver on tokio ([`Host`]) and
//! the simulated network ([`Network`]) run the same core.
//!
//! This is step 0.1: links and views. See `specs/001-links` and `specs/002-views`.

#![forbid(unsafe_code)]

pub mod contract;
pub mod core;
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
#[cfg(feature = "os-random")]
pub use random::OsRandom;
pub use random::{Random, Seeded};
#[cfg(feature = "tokio")]
pub use runtime::{Events, EventsReceiver, Group, Host, LeaveError, Stopped, SubscribeError, Subscription, events};
pub use sim::Network;

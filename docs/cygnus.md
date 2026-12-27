# cygnus

**egregora's default network layer: links on cygnus connections, each one admitted by cygnus (spec 001, FR-012).**

---

## 💡 About

🦢 [cygnus](https://github.com/vonmusl/cygnus) proves every peer's Ed25519 key in its handshake and admits it by the application's policy before anything else is said. `cygnus::Cygnus` puts egregora on top of that: every link is a cygnus connection of its own, so a link opens only to a peer cygnus proved and admitted, and it's named by that key. The module sits behind the feature `cygnus`, on by default, and it's the only place egregora names `cygnus-core`.

🔌 The application builds its endpoint — its key, its chain, its policy, its cryptographic backend — and hands it over, with the protocol the links run under:

```rust
use std::sync::Arc;
use egregora::cygnus::{Cygnus, Protocol};
use egregora::{Config, Host, OsRandom};

let endpoint = Arc::new(endpoint);           // a cygnus_core::transport::Endpoint, bound with `members` on
let (events, receiver) = egregora::events();
let adapter = Cygnus::new(Arc::clone(&endpoint), Protocol::Members, events)?;
let host = Host::start(adapter, receiver, OsRandom, signer, incarnation)?;  // the member's own signer
let group = host.join(Config::new(group_id), judge).await?;                // who is a member: the application's
```

🧩 `Protocol::Members`, the default, runs the links under cygnus's members' protocol — the one cygnus serves to the replication an application plugs in. `Protocol::Endpoint` runs them under the endpoint's own protocol instead. Either way, the adapter takes every connection opened on its protocol: one adapter per endpoint and protocol. Dropping it — the host that owns it stops — closes every link it holds.

---

## 📇 Addresses

🏷️ An address is the member's key, then the IP addresses and ports it's reached at — version 1 of the adapter's format, at most 256 bytes:

| Part | Bytes | |
|---|---|---|
| version | 1 | `1` |
| key | 32 | the member's Ed25519 key |
| locator, repeated | 7 or 19 | `4` + IPv4 + port, or `6` + IPv6 + port; the port big-endian |

✍️ `cygnus::address(key, locators)` writes one — as many whole locators as fit, in their order — and `cygnus::read` reads one back, strictly: another version, another family byte, a locator cut short or a byte after the last one refuses it, naming why and where. The member's own address is its key and the locators cygnus knows for it now.

📞 A dial reads the key. When the endpoint's members' table holds a record for it, or the address names no locator, cygnus dials the key alone and finds the record's locators and home relay, or the peers its configuration names — a record its owner signed beats addresses someone passed along. Otherwise it dials the address's locators, the way a first contact on a new network is reached.

---

## 🔗 A link's life

1. 📞 **Opening.** The dialing end opens the link's one stream, tag 0, as soon as cygnus admits the connection, and reports the link open with the key cygnus proved. The accepting end waits for that stream at most 5 s, the hello's deadline; another tag, or none in time, closes the connection.
2. 📨 **Sending.** `send` puts the message in the link's queue and returns at once — the driver never waits on the adapter. A writer task sends everything waiting in one call. At most 64 messages and 256 KiB wait on a link, those being sent included; past either, `send` is refused as full, naming the bound and giving the message back, and the link stays open. Once its queue has drained to half, the writer reports `Ready`, and the core hands over what waited in the link's lane ([core.md](core.md)). A thousand messages of 1 KiB published at once cross one link this way, with none lost.
3. 📬 **Receiving.** A reader task reports every whole message. A peer can't push more than the endpoint's message ceiling, which cygnus enforces before egregora sees a byte; egregora refuses anything over 64 KiB before decoding it.
4. 🚪 **Closing.** `close` ends the stream after what waits in the queue, then waits for the peer to close the connection — it does as soon as it reads the end — at most 5 s, after which it closes it itself. Closing a QUIC connection drops what's undelivered, so ending the stream first is how "after delivering what was sent" holds. The peer hears `CloseReason::Network("the peer ended the link")`; egregora's own reasons travel as its messages (Disconnect, Goodbye).

---

## 📏 Measures

⏱️ The adapter declares the round-trip time and the path's class. Both are reported when a link opens, then read again on two events: a path change cygnus publishes for the peer's key, and each message the link receives. The class is reported when it changed; the time when it moved by 5 ms or more — the margin by which iroh switches between two paths of one tier, so a smaller move can't change a choice.

🛣️ A path is `Direct` or `Relayed`, as iroh classes one: straight to the peer's IP address and port, or through a relay. A path inside one local network is a direct one and wins by its time; guessing "local" from an address would mislead, so egregora doesn't.

---

## 🔒 What it doesn't do

- 🔑 **No cryptography.** The application's cygnus backend proves each key and encrypts each link; egregora's library holds no backend. Its tests run on [cygnus-aws-lc](https://crates.io/crates/cygnus-aws-lc), as a development dependency alone.
- 🏗️ **No endpoint.** The adapter never builds one: the key, the chain, the policy, the relays and the backend are the application's, and the endpoint's type is the one place a public signature of egregora names cygnus.
- ⏲️ **No timer where an event exists.** Its only waits are the two 5 s ones above.

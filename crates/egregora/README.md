# egregora

**An overlay for a group of machines: links on any network layer that proves who is on the other end, a few neighbours each and a reserve to replace them, and messages every member hears once, signed and checked before they go on — on cygnus by default.**

## 📚 Contents

- [💡 About](#-about)
- [🧭 What's inside](#-whats-inside)
- [🦢 On cygnus](#-on-cygnus)
- [🎛️ Features](#️-features)
- [🚧 Status](#-status)
- [⚖️ License](#️-license)

---

## 💡 About

🕸️ `egregora` is the library behind [egregora](https://github.com/vonmusl/egregora): the network a group of machines builds on top of the links between them. Each member keeps links with a few neighbours, chosen by both ends, and a reserve of members to replace them; a member joins through the contacts you give it, and its join walks the group. A member publishes once, and every member applies the message once: signed by the member who wrote it, checked before anyone acts on it or passes it on, carried on a tree per origin. No server in the middle, no master to elect, no rendezvous to ask.

🔌 It never opens a socket for its links. A network adapter gives it links that name the peer by its Ed25519 key, keep what they carry secret and deliver whole messages in order; a link that can't keep that contract is refused. [cygnus](https://github.com/vonmusl/cygnus)'s adapter ships with it and is the default; any other network layer fits through the same contract.

🧠 Its core does no input or output and reads no clock of its own: the driver on tokio and the simulated network run the very same core, so what a thousand simulated members do in a test is what your machines do on a network.

---

## 🧭 What's inside

| Module | What it does |
|---|---|
| [`contract`](https://github.com/vonmusl/egregora/blob/master/docs/contract.md) | What a link must give egregora, what it may give, and `Adapter`, the one interface a network layer fills |
| [`wire`](https://github.com/vonmusl/egregora/blob/master/docs/wire.md) | The bytes on a link: the hello and thirteen messages in a strict subset of CBOR of egregora's own, every one bounded and numbered |
| [`core`](https://github.com/vonmusl/egregora/blob/master/docs/core.md) | The state machine: links, hellos, bounds, what waits on a full link, and one host's groups, with no input or output |
| [`views`](https://github.com/vonmusl/egregora/blob/master/docs/views.md) | Who each member keeps links with: an active view of 8 and a reserve of 32 by default, HyParView's design kept by events alone, with no periodic shuffle |
| [`messages`](https://github.com/vonmusl/egregora/blob/master/docs/messages.md) | What every member hears once: signed by its origin, checked against a window, the signature and your judge, carried on a tree per origin — PlumTree's design —, asked for when the tree fails it |
| [`runtime`](https://github.com/vonmusl/egregora/blob/master/docs/runtime.md) | The driver on tokio: `Host`, `Group`, and the adapter's events through a bounded channel |
| [`sim`](https://github.com/vonmusl/egregora/blob/master/docs/sim.md) | A network of members in one process, on simulated time, repeatable from a seed |
| [`random`](https://github.com/vonmusl/egregora/blob/master/docs/random.md) | Where every draw comes from: a trait, the system's randomness, a seeded generator |
| [`cygnus`](https://github.com/vonmusl/egregora/blob/master/docs/cygnus.md) | cygnus's adapter: every link a connection cygnus proved and admitted, named by the peer's key |

📖 The words egregora uses for its parts, and where its name comes from, are in [terminology.md](https://github.com/vonmusl/egregora/blob/master/docs/terminology.md).

---

## 🦢 On cygnus

🔐 You build the cygnus endpoint — its key, its chain, its admission policy and the cryptographic backend it runs on — and hand it over. `egregora` takes `cygnus-core` with none of its default features and brings no backend: the cryptography stays yours.

```rust
use std::sync::Arc;
use egregora::cygnus::{Cygnus, Protocol};
use egregora::{Config, Host, OsRandom};

let endpoint = Arc::new(endpoint);           // a cygnus_core::transport::Endpoint, bound with `members` on
let (events, receiver) = egregora::events();
let adapter = Cygnus::new(Arc::clone(&endpoint), Protocol::Members, events)?;
let host = Host::start(adapter, receiver, OsRandom, signer, incarnation)?;  // the member's own signer
let group = host.join(Config::new(group_id), judge).await?;                // who is a member: yours to say
group.publish(b"hello, group".to_vec(), None).await?;
```

📇 A member's address is its key and the IP addresses and ports it's reached at; a dial to a key alone reads cygnus's table of members instead. The round-trip time and whether a link is direct or relayed are reported when the link opens and whenever they change.

---

## 🎛️ Features

| Feature | Default | What it adds |
|---|---|---|
| `tokio` | on | The driver: `Host`, `Group` and the events channel |
| `os-random` | on | `OsRandom`, the operating system's randomness |
| `cygnus` | on | cygnus's adapter; it turns `tokio` on |

🪶 With none of them, what's left is the contract, the wire, the core, the views, the messages and the simulated network: no runtime, no network layer and no input or output.

---

## 🚧 Status

🌱 Young, and honest about it: 0.2, Rust 1.97 or later, and the interface will still move. 0.1 was links and views; 0.2 is messages, each heard once by every member, checked before it's relayed; staying awake to who is alive is 0.3, and the [road to 1.0](https://github.com/vonmusl/egregora#️-the-road-to-10) lists the rest. It is tested on the simulated network — a thousand members for ten minutes in seconds, a thousand members hearing every message under churn and with a forger among them — and over cygnus on loopback, in containers with no route out.

🔏 Every message is signed by its author and checked before it goes on: Ed25519, strict, with [ed25519-dalek](https://crates.io/crates/ed25519-dalek). `egregora` checks signatures and makes none: your `Signer` signs, and the secret key never enters the library. What keeps a link secret is the network layer's: cygnus's, by default, whose unaudited parts are each written in its [specifications](https://github.com/vonmusl/cygnus/tree/master/specs).

🔬 Running without the standard library, down to a microcontroller, is where it's headed: every module is written for it, and turning `std` off comes later.

---

## ⚖️ License

📄 Free software, under the **Mozilla Public License 2.0**, whose text, `LICENSE`, ships with the crate. A change to one of `egregora`'s files stays under it; a program that uses it — open or closed, linked any way, on a server or in firmware — keeps its own license, and only has to tell its users where this source is. Copyright © 2026 vonmusl.

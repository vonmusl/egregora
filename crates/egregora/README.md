# egregora

**An overlay for a group of machines: links on any network layer that proves who is on the other end, a few neighbours each and a reserve to replace them — on cygnus by default.**

## 📚 Contents

- [💡 About](#-about)
- [🧭 What's inside](#-whats-inside)
- [🦢 On cygnus](#-on-cygnus)
- [🎛️ Features](#️-features)
- [🚧 Status](#-status)
- [⚖️ License](#️-license)

---

## 💡 About

🕸️ `egregora` is the library behind [egregora](https://github.com/vonmusl/egregora): the network a group of machines builds on top of the links between them. Each member keeps links with a few neighbours, chosen by both ends, and a reserve of members to replace them; a member joins through the contacts you give it, and its join walks the group. No server in the middle, no master to elect, no rendezvous to ask.

🔌 It never opens a socket for its links. A network adapter gives it links that name the peer by its Ed25519 key, keep what they carry secret and deliver whole messages in order; a link that can't keep that contract is refused. [cygnus](https://github.com/vonmusl/cygnus)'s adapter ships with it and is the default; any other network layer fits through the same contract.

🧠 Its core does no input or output and reads no clock of its own: the driver on tokio and the simulated network run the very same core, so what a thousand simulated members do in a test is what your machines do on a network.

---

## 🧭 What's inside

| Module | What it does |
|---|---|
| [`contract`](https://github.com/vonmusl/egregora/blob/master/docs/contract.md) | What a link must give egregora, what it may give, and `Adapter`, the one interface a network layer fills |
| [`wire`](https://github.com/vonmusl/egregora/blob/master/docs/wire.md) | The bytes on a link: the hello and six messages in a strict subset of CBOR of egregora's own, every one bounded |
| [`core`](https://github.com/vonmusl/egregora/blob/master/docs/core.md) | The state machine: links, hellos, bounds and one host's groups, with no input or output |
| [`views`](https://github.com/vonmusl/egregora/blob/master/docs/views.md) | Who each member keeps links with: an active view of 8 and a reserve of 32 by default, HyParView's design kept by events alone, with no periodic shuffle |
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
let host = Host::start(adapter, receiver, OsRandom)?;
let group = host.join(Config::new(group_id)).await?;
```

📇 A member's address is its key and the IP addresses and ports it's reached at; a dial to a key alone reads cygnus's table of members instead. The round-trip time and whether a link is direct or relayed are reported when the link opens and whenever they change.

---

## 🎛️ Features

| Feature | Default | What it adds |
|---|---|---|
| `tokio` | on | The driver: `Host`, `Group` and the events channel |
| `os-random` | on | `OsRandom`, the operating system's randomness |
| `cygnus` | on | cygnus's adapter; it turns `tokio` on |

🪶 With none of them, what's left is the contract, the wire, the core, the views and the simulated network: no runtime, no network layer and no input or output.

---

## 🚧 Status

🌱 Young, and honest about it: 0.1, Rust 1.97 or later, and the interface will still move. 0.1 is links and views; a message reaching the whole group, checked before it's relayed, is 0.2, and the [road to 1.0](https://github.com/vonmusl/egregora#️-the-road-to-10) lists the rest. It is tested on the simulated network — a thousand members for ten minutes in seconds — and over cygnus on loopback, in containers with no route out.

⚠️ `egregora` 0.1 implements no cryptography. A message is authenticated by the link that carries it — the network layer proved the peer — and not yet signed by its author: signatures arrive with 0.2. What keeps a link secret is the network layer's: cygnus's, by default, whose unaudited parts are each written in its [specifications](https://github.com/vonmusl/cygnus/tree/master/specs).

🔬 Running without the standard library, down to a microcontroller, is where it's headed: every module is written for it, and turning `std` off comes later.

---

## ⚖️ License

📄 Free software, under the **Mozilla Public License 2.0**, whose text, `LICENSE`, ships with the crate. A change to one of `egregora`'s files stays under it; a program that uses it — open or closed, linked any way, on a server or in firmware — keeps its own license, and only has to tell its users where this source is. Copyright © 2026 vonmusl.

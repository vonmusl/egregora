# egregora

**The network a group of machines makes among themselves — found without a server, heard only by its members, and awake to who is alive.**

## 📚 Contents

- [💡 About](#-about)
- [🧠 The philosophy](#-the-philosophy)
- [🎯 Why egregora exists](#-why-egregora-exists)
- [🕯️ The name](#️-the-name)
- [🧭 How it works](#-how-it-works)
- [🗺️ The road to 1.0](#️-the-road-to-10)
- [🚧 Status](#-status)
- [🛠️ Development](#️-development)
- [⚖️ License](#️-license)

---

## 💡 About

🕸️ egregora is an overlay: the network a group of machines builds on top of the links between them. A member finds the others on its local network with a sealed beacon, or from the addresses you give it; keeps links with a few of them as neighbours; and when it publishes a message, the message reaches every member of the group, its body crossing each link once. No server in the middle, no master to elect, no rendezvous to ask — and when a link breaks, the group routes around it and catches up.

👁️ It is awake to who is alive. Neighbours keep a heartbeat between them; a neighbour gone silent is dialed again before it is suspected, a suspicion is signed and can be answered by the member it names, and only a suspicion nobody answers becomes a death. A member that stops says goodbye.

🔒 Only members are heard. Every link is admitted by the network layer underneath, and every message is signed by the member who wrote it and checked — the signature, whether its author belongs to the group, and your application's own check of the message — before anyone acts on it or passes it on. Nothing is relayed first and checked later; once it's checked, your application keeps it while egregora spreads it. Even the beacon is encrypted: an outsider on your network learns nothing about your group from it.

🔌 It runs on any network layer that authenticates and encrypts its links. [cygnus](https://github.com/vonmusl/cygnus), my peer-to-peer VPN, is the default; anything else that can say who is on the other end of a link and keep it secret can carry egregora through an adapter. [merkv](https://github.com/vonmusl/merkv), the replicated key-value store, runs on top of it. Together they're one family: **cygnus is the chain that admits you, egregora is the group it admits you into, and merkv is that group's memory.**

---

## 🧠 The philosophy

🧠 egregora is built on the same eight beliefs as cygnus and merkv, carried over to the network a group makes. Every goal, rule, specification and line of code here answers to them; the [constitution](.specify/memory/constitution.md) states them as tenets T1 to T8.

🏠 **T1 · The group lives on its members' machines.** The network that ties your machines together should be made of their own links — not of a server somebody else runs so they can find each other. The cloud in reverse.

🪙 **T2 · No trusted third party.** No broker, no rendezvous server, no coordinator between two members. Who said what is proven by a signature from the speaker's own key: mathematics, not somebody's word.

⛰️ **T3 · The group belongs to its owner.** Whoever owns a group decides who belongs to it and what it carries, and keeps it on their own ground. That's digital sovereignty, and it isn't negotiable.

🐃 **T4 · Free as in freedom.** Free software, in GNU's sense: run it, study it, change it, share it, build on it — under the Mozilla Public License 2.0, a change to its own files stays free. No account to close, no service to depend on.

🌳 **T5 · No center, no leader.** No hub, no elected master, no quorum to wait for. Every member carries what it hears, keeps going when it's cut off, and rejoins when it meets the others again.

🔋 **T6 · Small machines count.** The group has to hold a small board on a local network with little memory, a slow link that comes and goes and a clock that may never have been set — not only a server in a rack.

🪶 **T7 · Simple and layered.** A small core with the mechanisms; the network, the way members are found and whom to believe plugged in around it. Simple things stay simple.

🛡️ **T8 · Secure without compromise, and honest.** Every message checked before it is acted on or passed on, nothing readable to an outsider, every limit written down, and whatever egregora doesn't protect said out loud. I'd rather tell you than pretend.

---

## 🎯 Why egregora exists

🎯 Each goal names the beliefs that call for it; the constitution states them as goals G1 to G7.

| Goal | What it means | Because of |
|---|---|---|
| **G1 · Said once, heard by every member** | A message published once reaches the whole group, its body crossing each link once | T5, T6 |
| **G2 · Members find each other** | On a local network with no setup, elsewhere from the addresses you give — never through a stranger's server | T1, T2, T3 |
| **G3 · Only members are heard** | Every link admitted, every author judged and every signature checked before anything is passed on | T2, T3, T8 |
| **G4 · The group stays awake** | It knows within seconds who is alive, and a member wrongly suspected answers for itself | T5, T6 |
| **G5 · Any network, any machine** | cygnus by default, any authenticated, encrypted network through an adapter, from a server to a small board | T4, T6, T7 |
| **G6 · A foundation, not a product** | Mechanisms in the library, policies plugged in; merkv and cygnus build on it | T4, T7 |
| **G7 · Secure, private and honest by default** | Nothing an outsider can read, not even while members find each other | T8 |

---

## 🕯️ The name

🕯️ An **egregore** — *egrégora* in Portuguese, the form this project takes as its name, without the accent; *egregor*, *эгрегор*, in Russian — is a term of Western esotericism: an entity that arises from the shared thoughts of a group, with a force of its own that acts back on its members. The word is Greek, *egrēgoros*, "wakeful": the Watchers of the Book of Enoch. René Guénon, who preferred to call it a *collective entity*, described it as a force "made up … of the contributions of all its members past and present", greater "as the collectivity is older and is composed of a greater number of members".

🔮 It's a metaphor, the way cygnus is a swan — but an exact one. No other word describes this overlay so well:

| An egregore… | egregora… |
|---|---|
| is made by its members and owned by none | has no server and no coordinator: it exists while its members run it |
| is made of every member's contributions, past and present | carries what every member says, and outlives any one of them |
| grows stronger as it grows larger and older | gains paths with every member, so losing any one changes nothing |
| is addressed as a whole, and carries what it is given | lets a member publish once, to the group, and carries it to everyone |
| does not hear outsiders | relays only what admitted members signed; anything else has no effect |
| has no power beyond its own group | reaches only its own members, and says nothing readable to anyone else |
| is wakeful — a Watcher | watches who is alive, finds members on the network, notices who left |
| acts back on its members | tells each member whom to link to and what the group knows |

📖 The whole story — where the word comes from, what it meant to Lévi and to Guénon, why this spelling, and every term egregora uses for its own parts — is in [docs/terminology.md](docs/terminology.md).

---

## 🧭 How it works

🔌 **Any network, one contract.** egregora never opens a socket of its own for its links: a network adapter gives it links that name the peer by its Ed25519 key, keep what they carry secret and deliver it reliably and in order. cygnus's adapter is the default; a link that can't keep the contract is refused.

📡 **Found without a server.** On a local network, a member sends a small beacon to a multicast group: signed with its key, encrypted under the group's key, sent often after a change and rarely when everyone already knows, on a Trickle timer. Whoever hears a member it doesn't know opens a link, and the network layer decides whether to admit it. Elsewhere, members come from the addresses you configure and from the members the group already knows.

🤝 **A few neighbours, many in reserve.** Every member keeps links with a small, active set of neighbours, chosen by each other, and a larger reserve of addresses for when one fails — HyParView's design, kept by events alone: there is no periodic shuffle, and a settled group sends nothing.

🌳 **A tree per origin.** A message's body travels eagerly along a tree, and every other link hears only its name and asks for the body if the tree fails it — PlumTree's design, with a tree for each member that publishes. Each message is applied once, however many paths bring it, and every message is checked before it's relayed.

💓 **Awake.** Heartbeats between neighbours, a redial before any accusation, signed suspicions a member refutes for itself — SWIM's design, with Lifeguard's patience for a member that is slow itself.

🚦 **Commands before cargo.** Everything egregora carries has a class — commands, latest values, ordered events, payload — and each class waits in its own bounded queue, with its own priority, so a command never sits behind a large payload.

🔐 **Ed25519, and only Ed25519.** Every signature in egregora is Ed25519, and nothing can choose another. The beacon's cipher is ChaCha20-Poly1305 by default, or AES-256-GCM if you choose it.

---

## 🗺️ The road to 1.0

🗺️ Version 1 is egregora whole: everything above, specified, implemented and tested. It arrives in steps, each closed before the next begins.

| Step | What it brings |
|---|---|
| **0.1** | The core and the contract: the typed protocol, link events, a simulated network in memory, cygnus's adapter, and the neighbours with their reserve |
| **0.2** | Said once: a tree per origin, each message applied once, checked before it's relayed, repair driven by events |
| **0.3** | Checked and streamed: your application checks every message before it spreads, then keeps it while egregora spreads it; small messages pushed as datagrams, larger bodies asked for and read on a stream of their own, names and requests on the link's own stream, the four delivery classes, budgets instead of a size cap, and loss-tolerant messages |
| **0.4** | Awake: heartbeats, suspicion and refutation, goodbye, and the watch frozen when the network is gone |
| **0.5** | Found: the sealed beacon, seed addresses and dialing the members already known |
| **0.6** | The cheaper path and the split group: trees that prefer the cheaper link, and a group cut in two that finds itself again |
| **1.0** | All of it, with merkv replicating over it |

---

## 🚧 Status

> 🚧 **0.2 is built: said once.** On top of 0.1's links and views — the contract and its typed protocol, the hello and the bounds of every link, one host in many groups, the neighbours with their reserve, the driver on tokio, a simulated network that runs a thousand members for ten minutes in seconds, and cygnus's adapter —, a member now publishes once and every member applies the message once: signed by its origin, checked against the window, the signature and your judge before anyone acts on it or passes it on, carried on a tree per origin, asked for when the tree fails it, and lost only when nobody left can give it. A link that fills keeps what waits, bounded, instead of closing. All specified, implemented and tested — in a thousand simulated members, under churn and with a forger among them. Checking every message with your application, and a stream for every body, is 0.3; staying awake to who is alive, 0.4. Running egregora without the standard library, down to a microcontroller, is where it's headed: every module is written for it (constitution, Principle XVII), and turning `std` off comes later.

---

## 🛠️ Development

🧪 egregora is developed only through Spec-Driven Development with [Spec Kit](https://github.com/github/spec-kit): every change starts in a specification. [AGENTS.md](AGENTS.md) has the working rules, for people and coding agents alike.

```sh
mise run agent-setup -- <agent>   # Spec Kit's commands for your agent, generated and never tracked
mise run test                     # the contracts, then the native suites in a container with no route out
mise run lint                     # ShellCheck over every script
mise run spec-status              # what the specifications still ask for
```

---

## ⚖️ License

📜 egregora is free software, under the [Mozilla Public License 2.0](LICENSE). A change to one of egregora's own files stays under it, so what improves egregora comes back to everyone. A program that uses egregora — open or closed, linked any way, on a server or in firmware — keeps the license its author picks, and only has to tell its users where egregora's source is. Copyright © 2026 vonmusl.

🤝 A contribution to egregora is made under the same license.

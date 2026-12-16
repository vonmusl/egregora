# Contract

**What a link must give egregora, what it may give, and the one interface an adapter fills (spec 001, FR-001 to FR-004).**

---

## 💡 About

🤝 egregora runs on any network layer that gives it links. An adapter fits one to `contract::Adapter`: it says who this member is (`local`) and what it can do (`capabilities`), it dials an address, sends whole messages on a link and closes a link with a reason. Everything it learns goes the other way, as a `LinkEvent`: a link opened (naming the peer's key, proven by the network layer), a message, a link closed, a dial that failed, and, where it can, a round-trip time, the path's class and its interfaces going up or down.

✅ Five capabilities are required — mutual authentication that yields the peer's key, encryption, reliable ordered messages, link events and dialing — and four are optional: several streams, the round-trip time, the path's class and interface events. `Capabilities::check` names every missing required one, and a host or a simulated network refuses to start over an adapter that lacks any (`StartError::Missing`); an optional one that is missing only means egregora does without it.

🏷️ A member is its key (`MemberKey`, 32 bytes) and an address (`Address`, at most 256 opaque bytes that only the adapter reads). A group is named by a `GroupId` of 32 bytes the owner chooses. Keys and identifiers print as their first eight bytes in hexadecimal, enough to tell them apart in a log.

🚪 Every link that closes carries its `CloseReason`, so both ends — and the application, through `GroupEvent::LinkRefused` — know why: a duplicate, the member's own key, no key, another group, no common version, a hello or an answer that never came, too many links, a message too large or malformed, a request refused, a link no longer needed, a disconnection or a goodbye, the adapter stopped, or the network's own cause.

⚙️ The core never calls the adapter: it returns `Action`s — dial, send, close, set a timer, tell the application — and the driver ([runtime.md](runtime.md)) or the simulation ([sim.md](sim.md)) carries them out.

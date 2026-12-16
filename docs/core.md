# Core

**The state machine with no input or output: links, hellos and bounds, one host's groups, and the actions they ask for (spec 001, FR-005 to FR-011, FR-013, FR-014).**

---

## 💡 About

🧠 The core does no I/O and reads no clock. It is fed inputs — a `LinkEvent` or a fired timer — with the time and a source of randomness, and it answers with `Action`s. The same core runs under the tokio driver ([runtime.md](runtime.md)) and under the simulated network ([sim.md](sim.md)), so what the scenarios prove is what ships.

🏠 A `Router` is one member over one adapter, in any number of groups. A link this member dialed belongs to the group that asked for the dial. A link another member opened waits in a lobby, at most 64 and 5 seconds each, until the peer's hello names a group; a group this member did not join closes it as `OtherGroup`. A group's messages never travel on another group's links.

🔗 Each group's `Group` holds its links (`core::links`) and its views ([views.md](views.md)). The links keep one rule per concern:
- **The hello first.** Each end sends its hello first; anything else before it, a second hello, or a message under another version closes the link as malformed.
- **One link per member.** When two members dial each other at once, both keep the link the greater key dialed; when the same member dials again, the newer link stays.
- **Bounds.** At most 64 links per group; a message over 64 KiB is refused from its length alone; each link may send 64 messages in a burst and 64 per second after, counted from the messages' own times, and what goes over is dropped and counted (`Counts`), never queued.
- **Reasons.** Every close names its cause, and a link a group dialed that closes before it agreed tells the application (`LinkRefused`).

⏱️ The core sets only four timers: a link's hello deadline, a request's answer deadline, the next dial of the reserve, and the next try of the contacts. Everything else happens on an event.

📣 `GroupEvent`s tell the application what changed: both views whole, a neighbour taken or dropped and why, a reserve member taken or dropped, no contact answering, a link refused, an operation failed.

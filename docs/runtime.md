# Runtime

**The driver on tokio: one task per host, the adapter's events through a bounded channel, the application's calls as messages (spec 001, FR-002, FR-004, FR-013, FR-016; spec 002, FR-009; spec 003).**

---

## 💡 About

🏠 `Host::start(adapter, events, random, signer, incarnation)` checks the adapter's capabilities, refuses an incarnation of 0, has the signer sign a probe and checks it under the adapter's member key, and starts one task that owns the core ([core.md](core.md)) for every group the host joins. The application keeps the incarnation across starts, greater each time; the signer holds the member's secret key, which egregora never sees ([messages.md](messages.md)). The task takes one thing at a time — an event from the adapter, a call from the application, a timer whose instant came — and carries out the actions it caused before the next. A message the adapter refuses for being full goes back to the core, with every later message to that link in the same step, in order, when the adapter declares `ready`; any other refusal closes the link at once, and the core hears of it.

📥 The adapter reports through `Events`, a channel of 128: when the task falls behind, the adapter waits, so a burst slows the network layer rather than growing a queue. Dropping every `Events` tells the host its adapter stopped: every link is gone, and every call after answers `Stopped`.

👥 `Host::join(config, judge)` returns a `Group` for each group: `publish`, `send` (a body to one neighbour), `credential`, `judge_again`, `contacts`, `counts`, `leave` (a goodbye to each neighbour), and `subscribe`. The judge is the application's answer to who is a member; it's asked inside the host's task, so it answers at once, from what the application keeps. A subscription starts with both views whole, taken in the same step that adds the subscriber, so nothing slips between them and the changes after; each subscriber has 1 024 events of its own, and one that falls that far behind is dropped rather than waited for.

🧵 One task runs every group of a host, not one per group: the links are the host's, and the lobby where an inbound link waits for its hello is shared by every group, so one owner keeps them without locks.

🔌 Without the feature `tokio`, this module is not built: the `Router` is the same state machine, and the application drives it on whatever runtime it has.

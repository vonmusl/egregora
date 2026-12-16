# Runtime

**The driver on tokio: one task per host, the adapter's events through a bounded channel, the application's calls as messages (spec 001, FR-002, FR-004, FR-013; spec 002, FR-009).**

---

## 💡 About

🏠 `Host::start(adapter, events, random)` checks the adapter's capabilities and starts one task that owns the core ([core.md](core.md)) for every group the host joins. The task takes one thing at a time — an event from the adapter, a call from the application, a timer whose instant came — and carries out the actions it caused before the next. A message the adapter cannot send closes its link at once, and the core hears of it.

📥 The adapter reports through `Events`, a channel of 128: when the task falls behind, the adapter waits, so a burst slows the network layer rather than growing a queue. Dropping every `Events` tells the host its adapter stopped: every link is gone, and every call after answers `Stopped`.

👥 `Host::join` returns a `Group` for each group: `contacts`, `counts`, `leave` (a goodbye to each neighbour), and `subscribe`. A subscription starts with both views whole, taken in the same step that adds the subscriber, so nothing slips between them and the changes after; each subscriber has 1 024 events of its own, and one that falls that far behind is dropped rather than waited for.

🧵 One task runs every group of a host, not one per group: the links are the host's, and the lobby where an inbound link waits for its hello is shared by every group, so one owner keeps them without locks.

🔌 Without the feature `tokio`, this module is not built: the `Router` is the same state machine, and the application drives it on whatever runtime it has.

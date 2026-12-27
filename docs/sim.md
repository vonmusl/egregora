# Simulation

**A network of members in one process, on simulated time, repeatable from a seed: the bench every scenario of egregora runs on (spec 001, FR-011; spec 003).**

---

## 💡 About

🧪 `sim::Network` runs any number of members, each a `Router` over a simulated adapter, on a queue of events ordered by time. Links take the delay the test gives (10 ms by default); a dial arrives after it, and so does every message, whole and in order. The test can add members, join and leave groups, crash a member, cut a link, split the network in two and heal it, and read every member's views, counts and events.

✍️ Each member is added with a signer, a judge and an incarnation (`add_with`; `add` takes everyone, in incarnation 1, `sim::Everyone` being the judge that does). The keys come from test code — egregora makes none —, their secrets drawn from the network's generator (`secret`), so a seed still gives one run. The test can publish, send to a neighbour, give a credential and have the judges asked again; read how many links each body crossed (`carried`); and make a member alter every message it sends (`tamper`), to play a forger whose links are genuine.

🔁 One seed gives one run: every draw comes from `Seeded` ([random.md](random.md)), every collection whose order reaches an event is ordered, and no clock is read. A failing scenario is replayed exactly by its seed, with the trace of every input and every message sent.

📏 The adapter declares the capabilities the test chooses, so a scenario can run without any optional one and show the views settle alike.

⏱️ **Measured** (001 SC-004): a thousand members for ten simulated minutes, with 50 crashes and 50 joins, take 3.9 seconds on a Raspberry Pi 4 (BCM2711 at 2.1 GHz), release profile, one thread — 335 543 messages.

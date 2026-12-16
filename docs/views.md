# Views

**Who each member keeps links with: an active view chosen by both ends and a reserve to replace it, kept by events alone (spec 002).**

---

## 💡 About

👥 Each member keeps an active view of a few neighbours — 8 by default, 2 to 16 — and a reserve of members to replace them — 32 by default, 4 to 256. The design is HyParView's (Leitão, Pereira and Rodrigues, 2007), made event-driven: there is no periodic shuffle. The reserve fills from what happens — joins that pass through, neighbours that are dropped or lost, requests this member refuses, the contacts the application gives — and egregora's watch, from 0.3, will feed it too.

🚶 **A join.** A new member dials its contacts in order, one at a time, and sends a join to the first that answers. The contact takes it as a neighbour — dropping one at random if its view is full, and handing that one the joiner's walk at its end — answers, and sends one walk fewer than its active view holds, spread over its other neighbours. A walk starts with 6 hops and loses one at each member it reaches. The member it reaches with 3 left keeps the joiner in its reserve. The member it reaches with 1 or none left, or one with no other neighbour to pass it to, takes the joiner: it dials it and asks with low priority. A walk is never sent back to the joiner, and one that reaches a member already linked to the joiner walks on until its hops run out. In groups of a hundred, a joiner with one contact had a full active view within two seconds in every one of 40 seeds tried.

🙋 **A request.** A member with room asks a reserve member to be its neighbour: with high priority when it has no neighbour left, which is always accepted — a full view drops one at random to make room —, otherwise with low priority, accepted only with room. One request is in flight at a time, and one unanswered within 5 seconds counts as refused. A neighbour lost without a goodbye goes back to the reserve and is asked first: it has just lost a neighbour too, so it is the likeliest to have room.

⏳ **Waits.** A reserve member whose dial fails waits 1 second, then twice as long each time up to a minute, and leaves the reserve after 5 failures in a row. A member that refused is not asked again in the same round of repair; a round starts again when a neighbour is lost. While the active view is full, nobody is dialed, so a settled group sends nothing at all.

👋 **Leaving.** A member that leaves sends a goodbye to each neighbour and closes its links; the neighbours drop it at once and keep it out of their reserve. A neighbour that is dropped to make room is told so (`Disconnect`), and keeps the member that dropped it in its reserve.

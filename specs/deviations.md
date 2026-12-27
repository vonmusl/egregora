# Specification Deviations

**Every requirement the specification demands and the code does not meet yet — one row each. The list is empty before any new feature starts.**

---

## 📐 How this list is used

🧭 A **specification deviation** is a functional requirement in the `[pending]` state: the specification says the system MUST do it, and the code does not do it yet. It is written in two places that move together — the requirement's state in its domain's `spec.md`, and its row here — and `tests/contracts/spec-format.sh` refuses one without the other.

🚦 **This list MUST be empty before any new feature starts**, and before any specification is extended (constitution, "Specification deviations come first"). A deviation closes in one of two ways: the code comes to meet the requirement, or the maintainer changes the requirement and the code meets the new text on the same branch. **The row leaves in the same commit that changes the requirement's state.**

🔍 Code found breaking an `[implemented]` requirement is a deviation found: the requirement goes back to `[pending]`, gets its row here, and is fixed first. Only the maintainer opens a deviation on purpose.

---

## 📋 Open deviations

| Specification | Requirement | What the specification requires | What the code does today | Why it is open |
|---|---|---|---|---|
| `001-links` | FR-010 | The views' messages alone limited to a rate per link; the messages that spread bounded by their own limits | Every message on a link counts against one rate | Born in step 0.2, closes on its branch: the messages of 003-messages cross every link |
| `001-links` | FR-015 | Every message after the hello carries the sender's hop pair; a broken pair closes the link | No message carries a hop pair | Born in step 0.2, closes on its branch |
| `001-links` | FR-016 | A link that can take no more keeps what waits for it, bounded, without closing | A message the network layer refuses closes its link | Born in step 0.2, closes on its branch: a burst of messages fills a link's queue |
| `003-messages` | FR-001 | Publishing a body to the group, signed and named by origin, incarnation and sequence | No way to publish | Born in step 0.2, closes on its branch |
| `003-messages` | FR-002 | Every published message signed in Ed25519 over a canonical encoding, under a context of its own | Nothing is signed | Born in step 0.2, closes on its branch |
| `003-messages` | FR-003 | Every signature checked strictly before the message is acted on or passed on | Nothing is checked | Born in step 0.2, closes on its branch |
| `003-messages` | FR-004 | The application's judge asked of every origin: taking, refusing, holding | No judge | Born in step 0.2, closes on its branch |
| `003-messages` | FR-005 | An origin's credential carried once per link and given to the judge | No credential | Born in step 0.2, closes on its branch |
| `003-messages` | FR-006 | Each message applied once, by a window per origin marked only after the checks | No windows | Born in step 0.2, closes on its branch |
| `003-messages` | FR-007 | A tree per origin: eager bodies, lazy names, pruning | No tree | Born in step 0.2, closes on its branch |
| `003-messages` | FR-008 | Bodies pushed eagerly only below the bound of the link's class of path | No bodies travel | Born in step 0.2, closes on its branch |
| `003-messages` | FR-009 | Names announced in bounded frames, with no timer, never to a holder | No announcements | Born in step 0.2, closes on its branch |
| `003-messages` | FR-010 | Content names: the same content carried once whoever publishes it | No content names | Born in step 0.2, closes on its branch |
| `003-messages` | FR-011 | A missing body asked for on events, else at a deadline from the round-trip time; a lost one told | No repair | Born in step 0.2, closes on its branch |
| `003-messages` | FR-012 | Bodies kept to answer, bounded by count, bytes and age | Nothing kept | Born in step 0.2, closes on its branch |
| `003-messages` | FR-013 | Trees follow neighbours that leave and incarnations that change | No trees | Born in step 0.2, closes on its branch |
| `003-messages` | FR-014 | A body sent to one neighbour alone | No way to send to one neighbour | Born in step 0.2, closes on its branch |
| `003-messages` | FR-015 | The subscription tells of messages applied, bodies from a neighbour and messages lost | The subscription tells of the views alone | Born in step 0.2, closes on its branch |
| `003-messages` | FR-016 | Every table held for others bounded, refusals counted and given | No such tables | Born in step 0.2, closes on its branch |
| `003-messages` | FR-017 | The limits of messages taken per group within their ranges | No such limits | Born in step 0.2, closes on its branch |
| `003-messages` | FR-018 | Every failure of messages a typed error | No such errors | Born in step 0.2, closes on its branch |

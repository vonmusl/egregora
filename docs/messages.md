# Messages

**What every member hears once: messages signed by their origin, checked before they go on, carried on a tree per origin, and asked for when they don't come (spec 003).**

---

## 💡 About

✍️ **Publishing.** `Group::publish(body, content)` hands a body of at most 65 280 bytes to the whole group. The host signs it with the application's `Signer` — egregora never holds a secret key — over `egregora message v1` followed by `[group, origin, incarnation, sequence, content, body]` in egregora's CBOR subset, so a signature is good for one group, one message and one body alone. A message is named by its origin, the origin's incarnation and a sequence that starts at 1 in each incarnation; the incarnation is the application's restart count, at least 1, so a member that restarts never reuses a name. `Host::start` signs a probe with the signer and checks it under the member's key before anything else, and refuses a signer that signs for another key.

🔎 **Checked before it goes on.** A member does nothing with a body until it has checked it, in the order that costs least first:
1. **The window.** Each origin's last 1 024 sequences, for at most 8 192 origins: a body applied already, or one too far behind, is dropped for the price of a lookup.
2. **The signature.** Ed25519, strict, with ed25519-dalek. It's checked before the origin gets an entry of its own, so a forgery spends neither memory nor a place among the origins.
3. **The judge.** The application's answer to "is this origin a member?": `Member`, `NotMember` or `Hold`. It's asked once per origin and remembered until the origin's credential changes or the application calls `judge_again`. A held origin's messages wait, neither applied nor passed on — at most 1 024 and 1 MiB, the oldest dropped first — until the judge is asked again.

Only then is the body marked in the window, applied — the application hears `GroupEvent::Message` — and passed on. A refused body reaches no other member.

🪪 **Credentials.** A member may give bytes with its key (`Config::credential`): with cygnus, its signed record. They go once to each neighbour, ahead of the first of its messages that neighbour gets, and once per origin to a neighbour when this member passes on that origin's messages. egregora never reads them; the judge does.

🌳 **A tree per origin.** The design is PlumTree's (Leitão, Pereira and Rodrigues, 2007). A member sends a body eagerly to its eager neighbours in the origin's tree and only the body's name to the others. Every neighbour starts eager; a body that arrives a second time prunes the link it came on, from that origin's tree alone, so after the first message each origin's bodies cross each link once. Only bodies under 16 KiB go eagerly on a direct path, and none on a relayed one; the rest always travel as names, and the bodies are asked for. Names wait per neighbour, merged into ranges, and go in frames of at most 64 names and 16 KiB.

🩹 **Asking.** A name with no body behind it opens a wait. A wait asks at once when no eager neighbour can still push the body — the announcer is the origin's parent, the parent's link ended, or no other eager link is up — and when the link it depends on closes; otherwise at its safety deadline, 8 times the announcer's round-trip time, between 50 ms and 1 s, or 1 s with none measured. It asks the cheapest announcer first: a link not known to be down, then a direct path, then the shorter round trip. That request grafts the link back into the tree, on trial until the body comes. An announcer that no longer keeps the body answers `gone`, and the next is asked at once; when none is left, the application hears `GroupEvent::Lost`.

🚦 **Requests in flight.** At most 32 requests go to one neighbour at once. A wait whose announcers have no room is stalled, with no deadline, and is asked as soon as a request to one of them ends — the body came, `gone`, a deadline moved it on, the link closed — or a new announcer names the body. A neighbour whose link was full when it answered may send the body's name back instead: it can be asked again, after the announcers asked less often. A burst therefore pulls what it couldn't push at link speed, with no timer polling for room.

🏷️ **Content names.** A publisher may give a message a content name of 1 to 64 bytes, the same for the same content whoever publishes it. A member that applied a content — under any origin — treats every other copy as held: it's not asked for, applied or passed on again. At most 8 192 content names are remembered.

✉️ **A body to one neighbour.** `Group::send(to, body)` gives a body to a neighbour alone, unsigned — its link already proves who sent it. It's never passed on; the neighbour hears `GroupEvent::Direct`.

📦 **What's kept.** A member keeps the bodies it applied, to answer those who ask — 4 096 bodies, 4 MiB, 60 s by default —, trimmed when it keeps another and when its timer fires, never by a timer of its own. Each group has one timer, set for the earliest deadline among its waits.

🧮 **Bounds.** Every number above is a field of `Limits` (`Config::messages`), with its range; `Limits::validate` names the first one outside it. What a bound refuses is counted in `Counts::messages`, a `Refusals` that names each cause: a signature that failed, an origin the judge refused, a held message dropped, an earlier incarnation, a repeat, a message too late to tell from one, the member's own message come back, a full table of origins, of waits or of trees, a name dropped or a body sent as its name past a lane, a member that is no neighbour, and credentials past their bytes.

---

## 📏 Measured

⏱️ On the simulated network, from fixed seeds:
- **SC-001:** in a settled group of a thousand, one message, then five at once, are applied once by every member within two simulated seconds.
- **SC-002:** after an origin's first message, each of its next hundred crossed exactly 999 links, one per member that applied it: the tree had settled into a spanning tree.
- **SC-003:** while a fifth of a thousand leave and ten members publish ten messages each, all 800 members left were reachable five simulated seconds after the churn, and each applied every message once.
- **SC-004:** a neighbour that forges an origin's bodies, on links ten times faster than every other, leaves every genuine message applied and nothing forged passed on.

⚡ **SC-005:** one member with eight neighbours checks, applies and passes on a thousand messages of 1 KiB from one of them — 7 000 messages sent — in 297 to 308 ms on a Raspberry Pi 4 (BCM2711 at 2.1 GHz), in release: about 3 300 messages a second, most of it the Ed25519 check.

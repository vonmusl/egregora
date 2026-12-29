# Terminology

**Where egregora's name comes from, why it fits the overlay so closely, and the words egregora uses for its own parts.**

## 📚 Contents

- [🕯️ The egregore](#️-the-egregore)
- [✍️ Why this spelling](#️-why-this-spelling)
- [🔍 Why the name fits](#-why-the-name-fits)
- [⛓️ The chain, the group and the memory](#️-the-chain-the-group-and-the-memory)
- [📖 The words egregora uses](#-the-words-egregora-uses)
- [📚 Sources](#-sources)

---

## 🕯️ The egregore

🕯️ An **egregore** is a concept of Western esotericism: a non-physical entity that arises from the shared thoughts and emotions of a distinct group of people. It is made by the group, it has a force of its own, and it acts back on the members who made it. In a plainer sense, it is the collective mind of a community; in a modern, secular one, it is a collective that seems to act like a being in its own right — a nation, a company — though no one of its members decides what it does.

🏛️ The word is Greek. *Egrēgoros* means "wakeful", and the *egrēgoroi* are the **Watchers** of the Book of Enoch — those who stay awake. French made it *égrégore*, and, according to René Guénon, Éliphas Lévi was the first to use it, in the nineteenth century, for the entities a group creates. Lévi derived it from the Latin *grex*, "flock"; Guénon called that etymology improbable, the word being purely Greek.

📜 Guénon himself preferred to speak of a **collective entity**, and described it in *Perspectives on Initiation*: "Each collectivity can thus be regarded as possessing a subtle force made up in a way of the contributions of all its members past and present, and which is consequently all the more considerable and able to produce greater effects as the collectivity is older and is composed of a greater number of members." He also held that a prayer, "consciously or not, addresses itself most immediately to the collective entity", and reaches further only through it; some of his readers conclude that the prayers of those outside the community have no such effect.

---

## ✍️ Why this spelling

✍️ **egregora** is the egregore in Portuguese, *egrégora*, written without its accent; Russian says *egregor*, *эгрегор*, and French *égrégore*. It is the word itself, and it was free: no crate on crates.io and no project in the way. No other word has the same meaning — *thoughtform* can be one person's, *group mind* has no force of its own, *godform* is always a deity, a Roman *genius* existed before the group it guarded —, so the name is the concept, unchanged.

---

## 🔍 Why the name fits

🔍 egregora is an overlay: the network a group of machines builds over the links between them. Each trait of an egregore is a trait the overlay is built to have, and each is a principle of the [constitution](../.specify/memory/constitution.md).

| An egregore… | egregora… | Principle |
|---|---|---|
| is made by its members, and owned by none | has no server and no coordinator; it exists while its members run it, and stops when the last one leaves | I, VII, X |
| is made of the contributions of all its members, past and present | carries what every member says, and the group it forms outlives any one of them | V |
| grows stronger as it grows older and larger | gains links, paths and reserve with every member, so losing any one of them changes nothing | V, VI |
| is addressed as a whole, and carries on what it is given | lets a member publish once, to the group, and carries the message to every member | V |
| does not hear those outside the community | relays only what admitted members signed; a message from anyone else has no effect | III, IV |
| has no power beyond its own group | reaches only its own members, and says nothing an outsider can read, not even its beacon | X |
| is wakeful — a Watcher | watches who is alive, finds members on the network, and notices who left | VI, VII |
| acts back on its members | tells each member whom to link to, who is alive and what the group has said | XVI |

🌐 **Made by its members.** No member of egregora is special. There is no server to start first and no master to elect: the overlay is the sum of the links its members keep, and it exists exactly as long as they run it — which is what cygnus's philosophy asks of every part of the family.

📈 **Stronger as it grows.** Every member adds links and a place in other members' reserves; a message has more paths, and a member that fails leaves the others connected. Losing one member of a large group changes nothing anyone notices.

🗣️ **Addressed as a whole.** A member does not send a message to every other member, one by one: it publishes once, to the group, and the group carries it — along a tree for the body, by name everywhere else. That is the egregore's prayer, which goes to the collective and through it to everyone.

🚪 **Deaf to outsiders.** In that reading of Guénon, an outsider's prayer has no effect; neither does a message from anyone the group did not admit. The network layer refuses the link, and egregora checks every author, not only the neighbour that delivered the message.

👁️ **Wakeful.** The Watchers stay awake, and so does egregora: heartbeats between neighbours, suspicions a member answers for itself, a goodbye when a member leaves — and, on a local network, a beacon that lets the group notice a member that just arrived.

---

## ⛓️ The chain, the group and the memory

⛓️ Guénon also held that one enters a tradition only through an **unbroken chain** of transmission back to its origin. cygnus admits a machine the same way: by a chain of keys, each signed by the one above, back to the network's root. The three projects fit together along that line: **cygnus is the chain that admits you, egregora is the group it admits you into, and merkv is that group's memory** — the state its members share, signed and kept by all of them.

---

## 📖 The words egregora uses

📖 The specifications use these words, each with this meaning and no other.

| Term | Meaning |
|---|---|
| **group** | The members one egregora joins together. A group reaches only its own members |
| **member** | A machine in the group, named by its Ed25519 public key |
| **network layer** | What gives egregora its links — cygnus by default, anything else through an adapter |
| **adapter** | The code that fits a network layer to the contract |
| **contract** | What a link must give egregora, and what it may give: Principle III of the constitution |
| **link** | An authenticated, encrypted, reliable connection between two members, given by the network layer |
| **host** | One member over one adapter, in any number of groups |
| **contact** | A member the application names for a joiner to join through |
| **hello** | The first message on a link: the group it is for and the versions the sender speaks |
| **walk** | A join passed from neighbour to neighbour, so that members far from the contact learn of the joiner |
| **neighbour** | A member egregora keeps a link with, in its active view |
| **active view** | The few neighbours a member keeps links with, chosen by each other |
| **reserve** | The addresses a member keeps to replace a neighbour that fails |
| **judge** | The application's answer to one question: is this key, with the credential its messages carry, a member of the group? Yes, no, or hold until it knows |
| **check** | The application's own judgement of a message — its origin, the neighbour that brought it, its content name and its body —: take it, refuse it, or say it already holds it. No group runs without one |
| **budget** | The bytes a member lets a link, or the whole group, hold while it takes bodies in; a body is asked for only when its budget has room, and its length set aside until it is done |
| **push** | Sending a whole message unasked to a neighbour on its origin's tree — as a datagram where the link gives them, and only when it fits one; a larger body is named, and asked for |
| **loss-tolerant** | A message its sender marks so: it travels as a datagram, and a lost one is never named, asked for or sent again |
| **credential** | Bytes the application gives with its key, which its judge reads — with cygnus, the member's signed record |
| **content name** | Bytes a publisher gives a message, the same for the same content whoever publishes it, so the group carries that content once |
| **hop pair** | The sender's incarnation and a count that only grows, carried by every message on a link |
| **origin** | The member that first published a message |
| **incarnation** | A number a member raises at every start, and to refute a suspicion; the application keeps it across restarts |
| **sequence** | The number of a message within its origin's incarnation |
| **tree** | The links a message's body travels on eagerly; each origin has its own |
| **eager**, **lazy** | Sending a message's body, or only its name, to a neighbour |
| **window** | What a member remembers of an origin's sequences, so that it applies each message once |
| **message** | A body a member published to its group, with its name, its content name when it has one, and its origin's signature |
| **name** | A message's origin, incarnation and sequence: what a member announces, asks for and applies once |
| **signer** | What the application hands in to sign as the member: its key, and Ed25519 signatures by it; egregora never holds the secret |
| **wait** | A body named and not yet received: who named it, who was asked, and its deadline |
| **announcer** | A neighbour that named a body a member waits for, and may be asked for it |
| **trial** | A link a request grafts back into an origin's tree, kept only if the body it asked for comes on it |
| **lane** | What waits for a link that can take no more, in order and bounded, until it can |
| **beacon** | The small, signed and encrypted message a member sends to a multicast group of its local network so the others can find it |
| **group key** | The key the owner gives, under which the beacon is encrypted |
| **seed** | An address the owner configures, to find members where no beacon reaches |
| **discovery** | Any way of finding members: the beacon, seeds, or the members the group already knows |
| **watch** | egregora's detection of who is alive |
| **heartbeat** | The small message neighbours exchange to show they are alive |
| **suspicion** | A signed statement that a member may be dead, which the member can refute |
| **refutation** | A member's answer to a suspicion: a new incarnation, signed by its own key |
| **goodbye** | A member's statement that it is leaving or restarting |
| **delivery class** | How a message waits: a command, a latest value, an event or payload |

---

## 📚 Sources

📚 The concept, its etymology and Guénon's view: [Egregore](https://en.wikipedia.org/wiki/Egregore) (Wikipedia), [egregore](https://en.wiktionary.org/wiki/egregore) (Wiktionary), and René Guénon, *Perspectives on Initiation*, on the collective entity and on the initiatic chain. The papers behind each mechanism — HyParView, PlumTree, SWIM, Lifeguard, Trickle — are in the catalogue of standards, [specs/standards.md](../specs/standards.md).

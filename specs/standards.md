# Normative References

**The catalogue of standards, protocol specifications and technical references egregora's specifications cite — one entry per document, with the identifier used in citations, the reference edition, what it governs here, how the text is obtained and the name of the file the text is looked for in.**

---

## 📐 How this catalogue is used

🔖 Every specification in `specs/` cites a standard by the **identifier** in the first column, followed by the clause: `[RFC-8032] §5.1`, `[RFC-6206] §4.2`. An identifier that is not in this file cannot appear in a specification — whoever needs a new reference first adds its row here.

📁 The texts **are not in the repository**: many are under copyright. They are read from the folder named by the environment variable **`EGREGORA_STANDARDS_DIR`**, and the **File** column gives the exact name expected inside it. Papers and project documents live in its `literature/` subfolder.

⚠️ A clause is cited as verified only when it was checked against the full text. When the file is not in the folder, or the text is paid, the citation carries the mark **`(clause not verified)`** in the specification itself. A paid text is never asked for: it is cited from public material.

🏷️ In the **Access** column: **paid** is sold by the publisher named; **free** is published in full by the publisher itself or by the authors; **draft** is an IETF working document, free and without an RFC number yet.

---

## 🔐 Cryptography — Ed25519 only, Bernstein's primitives first

🥇 **egregora signs with Ed25519 and nothing else**: it is the one signature algorithm its code may use, and no configuration can choose another. Where egregora encrypts — its discovery beacon, the one message it sends outside the network layer's links —, the cipher is chosen from a closed list, **ChaCha20-Poly1305 first**. egregora's preference is for **Daniel J. Bernstein's primitives and their descendants**; where there is a choice, they win over a primitive designed by **NIST** or the **NSA**. The public record behind that trust is in this section: a random number generator designed by the NSA and standardized by NIST carried a back door ([LIT-DUAL-EC]), and NIST's elliptic curves grow from seeds that were never explained, while every constant of Curve25519 is justified ([LIT-SAFECURVES]). AES-256-GCM stays on the list as the one alternative an owner may choose, for hardware that accelerates it.

📚 **NIST** documents stay in this catalogue for **practice** — controls, secure development — and for the one cipher an owner may choose instead of the default; never to choose a default algorithm.

| ID | Document | Edition | Governs here | Access | File |
|---|---|---|---|---|---|
| `DJB-ED25519` | D. J. Bernstein, N. Duif, T. Lange, P. Schwabe, B.-Y. Yang — *High-speed high-security signatures* | 2011-09-26 | The one signature egregora uses: on every message a member originates, and on the beacon | free (authors) | `literature/PAPER-Ed25519-Bernstein-2011.pdf` |
| `RFC-8032` | RFC 8032 — *Edwards-Curve Digital Signature Algorithm (EdDSA)* | 2017 | Ed25519: keys, signing and verification | free (IETF) | `RFC-8032.txt` |
| `RFC-8439` | RFC 8439 — *ChaCha20 and Poly1305 for IETF Protocols* | 2018 | The default cipher of the discovery beacon | free (IETF) | `RFC-8439.txt` |
| `NIST-800-38D` | NIST SP 800-38D — *Recommendation for Block Cipher Modes of Operation: Galois/Counter Mode (GCM) and GMAC* | 2007 | AES-256-GCM, the one alternative cipher an owner may choose for the beacon | free (NIST) | `NIST-SP-800-38D.pdf` |
| `LIT-DUAL-EC` | D. J. Bernstein, T. Lange, R. Niederhagen — *Dual EC: A Standardized Back Door* | 2015-07-31 | The documented reason for preferring Bernstein over NIST and the NSA | free (authors) | `literature/PAPER-Dual-EC-Bernstein-Lange-Niederhagen-2015.pdf` |
| `LIT-SAFECURVES` | D. J. Bernstein, T. Lange — *SafeCurves: choosing safe curves for elliptic-curve cryptography* | site, read on 2026-12-16 | Rigid constants: why Curve25519 and not NIST's curves | free (authors) | `literature/SAFECURVES-index.html` |
| `LIT-AWS-LC` | aws-lc-rs — Rust bindings to AWS-LC, Amazon's open-source cryptographic library | project documentation, read on 2026-12-16 | The implementation of the beacon's ciphers | free (online: docs.rs/aws-lc-rs, github.com/aws/aws-lc-rs) | — |
| `LIT-ED25519-DALEK` | ed25519-dalek — the dalek project's Ed25519 for Rust, on curve25519-dalek; audited by Quarkslab in 2019, an audit that predates its current major version | project documentation, read on 2026-12-27 | The implementation of every signature egregora makes and checks, verified strictly | free (online: docs.rs/ed25519-dalek) | — |

---

## 🕸️ Membership and dissemination

| ID | Document | Edition | Governs here | Access | File |
|---|---|---|---|---|---|
| `LIT-HYPARVIEW` | J. Leitão, J. Pereira, L. Rodrigues — *HyParView: a membership protocol for reliable gossip-based broadcast* (DSN '07) | 2007 | The neighbours: a small active view every member keeps links with, and a passive reserve for when one fails | free (authors) | `literature/PAPER-HyParView-Leitao-2007.pdf` |
| `LIT-PLUMTREE` | J. Leitão, J. Pereira, L. Rodrigues — *Epidemic Broadcast Trees* (SRDS '07) | 2007 | Eager push along a tree and lazy announcement elsewhere: a message's body crosses each link once, and a broken tree repairs itself | free (authors) | `literature/PAPER-Plumtree-Leitao-2007.pdf` |
| `LIT-ANTI-ENTROPY` | A. Demers, D. Greene, C. Hauser, W. Irish, J. Larson, S. Shenker, H. Sturgis, D. Swinehart, D. Terry — *Epidemic Algorithms for Replicated Database Maintenance* (PODC '87) | 1987 | Rumor spreading: how a message reaches every member with no coordinator | free (authors) | `literature/PAPER-Epidemic-Demers-1987.pdf` |
| `RFC-4303` | RFC 4303 — *IP Encapsulating Security Payload (ESP)* | 2005 | The anti-replay window (§3.4.3), the model of each origin's window: the latest sequence and a bitmap of those just behind it | free (IETF) | `RFC-4303.txt` |
| `LIT-IROH-GOSSIP` | n0 — *iroh-gossip*: HyParView membership and PlumTree broadcast over iroh connections, per topic | 0.103.0, read on 2026-12-16 | The closest existing overlay, and what egregora does differently: it checks before it relays, keeps one tree per origin, watches liveness and finds members on a local network | free (online: docs.rs/iroh-gossip) | — |

---

## 💓 Liveness

| ID | Document | Edition | Governs here | Access | File |
|---|---|---|---|---|---|
| `LIT-SWIM` | A. Das, I. Gupta, A. Motivala — *SWIM: Scalable Weakly-consistent Infection-style Process Group Membership Protocol* (DSN 2002) | 2002 | Failure detection: direct and indirect probes, suspicion before death, the incarnation number a member refutes a suspicion with | free (authors) | `literature/PAPER-SWIM-Das-2002.pdf` |
| `LIT-LIFEGUARD` | A. Dadgar, J. Phillips, J. Currey — *Lifeguard: Local Health Awareness for More Accurate Failure Detection* | arXiv:1707.00788 | A member that is slow itself grows more patient before it accuses; suspicions confirmed by several members end sooner | free (authors) | `literature/PAPER-Lifeguard-Dadgar.pdf` |

---

## 📡 Discovery

| ID | Document | Edition | Governs here | Access | File |
|---|---|---|---|---|---|
| `RFC-6206` | RFC 6206 — *The Trickle Algorithm* | 2011 | The beacon's timer: frequent after a change, rare when every member already knows | free (IETF) | `RFC-6206.txt` |
| `RFC-1112` | RFC 1112 — *Host Extensions for IP Multicasting* | 1989 | IPv4 multicast: how the beacon reaches every host of a local network | free (IETF) | `RFC-1112.txt` |
| `RFC-4291` | RFC 4291 — *IP Version 6 Addressing Architecture* | 2006 | IPv6 multicast addresses and their scopes (§2.7): which group the beacon is sent to | free (IETF) | `RFC-4291.txt` |

---

## 🔌 Network layers

| ID | Document | Edition | Governs here | Access | File |
|---|---|---|---|---|---|
| `RFC-9000` | RFC 9000 — *QUIC: A UDP-Based Multiplexed and Secure Transport* | 2021 | The model of a link egregora uses best: independent streams with their own priorities (§2), a stream the receiver stops reading (§3.5), and flow control the receiver drives (§4) | free (IETF) | `RFC-9000.txt` |
| `RFC-9221` | RFC 9221 — *An Unreliable Datagram Extension to QUIC* | 2022 | Datagrams a link may give: delivered whole or not at all, never resent, not flow-controlled, no larger than the path carries now (§5) — for the messages egregora pushes and those it never repairs | free (IETF) | `RFC-9221.txt` |
| `RFC-9308` | RFC 9308 — *Applicability of the QUIC Transport Protocol* | 2022 | How an application maps its traffic onto QUIC: data that must stay in order on one stream, independent data on streams of its own, stream limits (§4.5), a message read as it comes and the deadlocks of a stream left unread (§4.4), packing data into packets (§5), datagrams not flow-controlled (§15) | free (IETF) | `RFC-9308.txt` |
| `RFC-9002` | RFC 9002 — *QUIC Loss Detection and Congestion Control* | 2021 | The smoothed round-trip time a network layer may hand egregora for its timers and its choice of paths | free (IETF) | `RFC-9002.txt` |
| `LIT-IROH` | n0 — *iroh*: QUIC endpoints dialed by public key, with relays and hole punching | 1.7.0, read on 2026-12-26 | The transport under cygnus, egregora's default network layer; how it classes a path — an IP path or a relay — and chooses among them | free (online: docs.rs/iroh, github.com/n0-computer/iroh) | — |
| `LIT-MEMBERLIST` | HashiCorp — *memberlist*: a SWIM-based membership library and its `Transport` interface | read on 2026-12-16 | Precedent for a membership protocol written against a network interface rather than a network: packets, streams and dialing, with QUIC, TLS and HTTP/2 transports written by others | free (online: pkg.go.dev/github.com/hashicorp/memberlist) | — |
| `LIT-LIBP2P` | libp2p — *Connections* specification: a raw transport upgraded to an authenticated, multiplexed connection | read on 2026-12-16 | Precedent for an overlay that runs over any transport once it is authenticated and multiplexed | free (online: github.com/libp2p/specs) | — |

---

## 🧱 Encoding

| ID | Document | Edition | Governs here | Access | File |
|---|---|---|---|---|---|
| `RFC-8949` | RFC 8949 — *Concise Binary Object Representation (CBOR)* | 2020 | A candidate encoding of egregora's messages; its deterministic encoding (§4.2) as the model of the one byte string a signature covers | free (IETF) | `RFC-8949.txt` |

---

## 🛡️ Security practice

| ID | Document | Edition | Governs here | Access | File |
|---|---|---|---|---|---|
| `RFC-7228` | RFC 7228 — *Terminology for Constrained-Node Networks* | 2014 | The small machines egregora is built for: their classes of memory and their links | free (IETF) | `RFC-7228.txt` |
| `ETSI-303-645` | ETSI EN 303 645 — *Cyber Security for Consumer Internet of Things: Baseline Requirements* | v3.1.3, 2024 | Small devices: secure communication, input validation, resilience to outages, exposed attack surfaces | free (ETSI) | `ETSI-EN-303-645-v3.1.3.pdf` |
| `NIST-800-53` | NIST SP 800-53 — *Security and Privacy Controls* | rev. 5 | Control catalogue: SC-5, SC-8, SI-10, SI-11 | free (NIST) | `NIST-SP-800-53r5.pdf` |
| `NIST-800-218` | NIST SP 800-218 — *Secure Software Development Framework (SSDF)* | 1.1, 2022 | Third-party dependencies and the software supply chain | free (NIST) | `NIST-SP-800-218.pdf` |

---

## 🐾 Family

| ID | Document | Edition | Governs here | Access | File |
|---|---|---|---|---|---|
| `LIT-CYGNUS` | cygnus — a peer-to-peer VPN on iroh, inspired by Yggdrasil: its constitution and specifications | site, read on 2026-12-26; `cygnus-core` 0.2.0 | The philosophy egregora shares — free software, no trusted third party, the owner's sovereignty —, the shape of its workflow, and egregora's default network layer | free (online: github.com/vonmusl/cygnus) | — |
| `LIT-MERKV` | merkv — a replicated, signed key-value store: its constitution and specifications | site, read on 2026-12-16 | The sibling that replicates state over egregora: what it expects of an overlay | free (online: github.com/vonmusl/merkv) | — |

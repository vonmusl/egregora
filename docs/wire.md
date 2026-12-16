# Wire

**The bytes on a link: the hello, six messages, one encoding, and every rule a decoder checks (spec 001, FR-008 to FR-010; [contracts/wire.md](../specs/001-links/features/001-links-and-views/contracts/wire.md)).**

---

## 💡 About

📦 Every message is a small array in a subset of CBOR (RFC 8949) of egregora's own: unsigned integers, byte strings and arrays, each in its shortest form, nothing else. The hello is `[0, group, versions]`; every other message is `[type, version, …]`, with types 1 to 6: join, forward join, neighbour request, its answer, disconnect and goodbye. One encoding means one decoder to audit, with no library between the bytes and the checks.

🔒 The decoder is strict. A message over 64 KiB is refused before a byte of it is read; a truncated item, an unknown type, a field out of its bound (at most 6 hops, 1 to 8 versions in ascending order, an address of at most 256 bytes), a non-shortest integer or bytes left over each give an `Error` naming the message type, the offset and the rule broken. The core turns it into a closed link, never into a guess.

🔢 Versions are a list each member sends in its hello; both ends use the highest version they share, and a link with none in common closes. Only version 1 exists today; a member that later speaks 2 will still reach one that speaks only 1.

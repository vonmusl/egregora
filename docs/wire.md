# Wire

**The bytes on a link: the hello, thirteen messages, one encoding, and every rule a decoder checks (spec 001, FR-008 to FR-010, FR-015; spec 003; [contracts/wire.md](../specs/003-messages/features/007-messages/contracts/wire.md)).**

---

## 💡 About

📦 Every message is a small array in a subset of CBOR (RFC 8949) of egregora's own: unsigned integers, byte strings and arrays, each in its shortest form, nothing else. The hello is `[0, group, versions]`; every other message is `[type, version, incarnation, count, …]`. Types 1 to 6 are the views' — join, forward join, neighbour request, its answer, disconnect and goodbye —, and 7 to 13 the messages' ([messages.md](messages.md)): a credential, a signed message, a frame of names, a request for a body, a prune, the answer that a body is gone, and a body to one neighbour. One encoding means one decoder to audit, with no library between the bytes and the checks.

🔢 **The hop pair.** `incarnation` and `count` number every message after the hello: the sender's incarnation, and a count that is one for the whole host, starts at 1 at each start and grows with every message. The receiver closes a link whose pair has a zero, an incarnation below the greatest it heard from that member on any link, or a count that does not grow on that link — a replay or a stale process can't speak for the member.

✍️ **What a signature covers.** `signed_bytes` gives the bytes an origin signs: `egregora message v1`, then `[group, origin, incarnation, sequence, content, body]` in the same encoding. The group and the name are inside, so a signature never moves to another group, another sequence or another body.

🔒 The decoder is strict. A message over 64 KiB is refused before a byte of it is read, and a frame of names over 16 KiB once its type is read; a truncated item, an unknown type, a field out of its bound (at most 6 hops, 1 to 8 versions in ascending order, an address of at most 256 bytes, a content name of 1 to 64 bytes, a credential of at most 16 KiB, at most 64 names in a frame, a zero in a hop pair or a name), a non-shortest integer or bytes left over each give an `Error` naming the message type, the offset and the rule broken. The core turns it into a closed link, never into a guess. `kind_of` reads a message's type alone, for an observer that counts without decoding.

🔢 Versions are a list each member sends in its hello; both ends use the highest version they share, and a link with none in common closes. Version 2 is the only one: 0.2 replaced version 1, which no published member needs, and a member that later speaks 3 will still reach one that speaks only 2.

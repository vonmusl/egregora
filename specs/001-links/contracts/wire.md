# Contract: egregora's Protocol, Version 1

**Specifications**: [001-links](../spec.md) FR-008 to FR-010, [002-views](../../002-views/spec.md) ·
**Research**: [R5](../research.md)

Every message on a link is one definite CBOR array (RFC 8949 §4.2.1), written by egregora's own encoder
in the shortest form, at most 64 KiB. The decoder takes only what the encoder writes, and refuses —
closing the link as `Malformed`, naming the message type — any non-shortest head, indefinite length,
major type other than an unsigned integer, a byte string or an array, wrong item count, unknown type,
field out of bound, or byte after the end. A message over 64 KiB closes the link as `TooLarge` before
a byte of it is decoded.

A **member** is a two-item array: its key (byte string, 32 bytes) and its address (byte string, at
most 256 bytes).

## The hello — first each way, on every link

`[0, group, versions]`

| Item | CBOR | Bound |
|---|---|---|
| `0` | unsigned integer | the hello's type |
| `group` | byte string | 32 bytes |
| `versions` | array of unsigned integers, ascending, no repeat | 1 to 8 |

Both ends use the highest version both name. Another group, no version in common, or no hello within
5 s closes the link, naming the cause. Any message before the hello is `Malformed`.

## The messages of the views — after the hello

Each is `[type, version, …]`, `version` being the one the hellos agreed.

| Type | Message | Items after the version | Sent when |
|---|---|---|---|
| 1 | Join | member | a member joins through this one |
| 2 | Forward join | member, hops left (0–6) | a join walks on |
| 3 | Neighbour | priority: 0 low, 1 high | asking to become a neighbour |
| 4 | Neighbour answer | 0 refused, 1 accepted | answering it |
| 5 | Disconnect | — | making room: the receiver keeps the sender in its reserve |
| 6 | Goodbye | — | leaving on purpose: the receiver keeps the sender out of its reserve |

A join or forward join that walks longer than 6 hops is refused (002 FR-010).

## Vectors

The tests carry every message above encoded with fixed keys and addresses, byte by byte, and a
non-shortest form of each head, refused.

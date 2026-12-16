# Contract: egregora's Protocol, Version 1

**Specifications**: [001-links](../../../spec.md) FR-008 to FR-010, [002-views](../../../../002-views/spec.md) ·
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
| 1 | Join | member | a member joins through this one; answered with a neighbour answer |
| 2 | Forward join | member, hops left (0–6) | a join walks on |
| 3 | Neighbour | priority: 0 low, 1 high | asking to become a neighbour |
| 4 | Neighbour answer | 0 refused, 1 accepted | answering it |
| 5 | Disconnect | — | making room: the receiver keeps the sender in its reserve |
| 6 | Goodbye | — | leaving on purpose: the receiver keeps the sender out of its reserve |

A join or forward join that walks longer than 6 hops is refused (002 FR-010).

**How a join travels.** The joiner dials a contact and sends `Join` with itself as the member. The
contact takes it as a neighbour and answers `Neighbour answer` 1, then sends one `Forward join` fewer
than its active view holds, each with 6 hops left, spread in turn over its other neighbours. A forward
join from a member that is not a neighbour is ignored. A member that receives one with 3 hops left
keeps the joiner in its reserve. One that receives it with 1 hop or none left, or that has no
neighbour to pass it to but the sender and the joiner, takes the joiner: it dials the joiner's address
and sends `Neighbour` 0, which the joiner accepts while its active view has room. Any other passes it
on, with one hop less, to a neighbour drawn at random other than the sender and the joiner. A member
that holds the joiner as a neighbour already passes it on too, and lets it end only when no hop is
left. A member that drops a neighbour to make room for a new one first sends that neighbour a
`Forward join` naming the new one with 0 hops, then `Disconnect`.

## Vectors

The tests carry every message above encoded with fixed keys and addresses, byte by byte, and a
non-shortest form of each head, refused.

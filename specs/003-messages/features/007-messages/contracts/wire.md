# Contract: egregora's Protocol, Version 2

**Specifications**: [001-links](../../../../001-links/spec.md) FR-008 to FR-010, FR-015, FR-016;
[002-views](../../../../002-views/spec.md); [003-messages](../../../spec.md) · **Research**: [R7](../research.md),
[R8](../research.md), [R10](../research.md), [R14](../research.md)

Version 2 replaces version 1: a member of 0.2 names `[2]` in its hello and closes a link whose peer
names only 1 (no version in common). Everything version 1 said of the encoding still holds: every
message is one definite CBOR array (RFC 8949 §4.2.1), written by egregora's own encoder in the
shortest form, at most 64 KiB; the decoder takes only what the encoder writes and refuses — closing the
link as `Malformed`, naming the message type — any non-shortest head, indefinite length, major type
other than an unsigned integer, a byte string or an array, wrong item count, unknown type, field out of
bound, or byte after the end. A message over 64 KiB closes the link as `TooLarge` before a byte of it is
decoded.

A **member** is a two-item array: its key (byte string, 32 bytes) and its address (byte string, at most
256 bytes). A **key** is a byte string of 32 bytes.

## The hello — first each way, on every link

`[0, group, versions]`, as in version 1: the group (32 bytes) and the versions, ascending, 1 to 8 of
them. A member of 0.2 sends `[2]`.

## Every other message

`[type, version, incarnation, count, …]`

| Item | CBOR | Bound |
|---|---|---|
| `type` | unsigned integer | 1 to 13 |
| `version` | unsigned integer | the version the hellos agreed |
| `incarnation` | unsigned integer | 1 or more; not below the greatest the receiver heard from the sender |
| `count` | unsigned integer | 1 or more; greater than the last on this link at the same incarnation |

A broken hop pair closes the link as `Malformed`, naming the hop (001 FR-015).

## The messages of the views — types 1 to 6

Their items after the hop pair are version 1's: join (member), forward join (member, hops left 0–6),
neighbour (priority 0 or 1), neighbour answer (0 or 1), disconnect, goodbye. They alone count against a
link's rate of 64 a second (001 FR-010).

## The messages of 003 — types 7 to 13

| Type | Message | Items after the hop pair | Bounds |
|---|---|---|---|
| 7 | Credential | origin (key), credential (bytes) | credential 1 to 16 KiB |
| 8 | Message | origin (key), incarnation, sequence, content name (bytes), body (bytes), signature (bytes) | incarnation ≥ 1; sequence ≥ 1; content name 0 to 64 bytes, 0 meaning none; body to the bound of a body; signature 64 bytes |
| 9 | Names | an array of 1 to 64 announcements | 16 KiB in all, as encoded |
| 10 | Want | origin (key), selector, graft (0 or 1) | — |
| 11 | Prune | origin (key) | — |
| 12 | Gone | origin (key), selector | — |
| 13 | Direct | body (bytes) | to the bound of a body |

An **announcement** is one of:

- `[0, origin, incarnation, first, last]` — a range of an origin's sequences, `1 ≤ first ≤ last`,
  `last − first < 1024`;
- `[1, origin, content]` — one content, by its content name (1 to 64 bytes), in that origin's tree.

A **selector** is one of `[0, incarnation, sequence]` (one message, by its name in the origin's tree)
and `[1, content]` (one content, by its content name).

**The signed bytes** of a message (type 8) are the ASCII string `egregora message v1`, then the
encoding of `[group, origin, incarnation, sequence, content name, body]` in the same subset. The
signature is Ed25519 without prehash ([RFC-8032] §5.1.6) by the origin's key, and is checked strictly
(§5.1.7). The group signed is the link's; the string is never sent.

**Before a message**: a member sends type 7 for an origin on a link before the first type 8 of that
origin on it, and again when the origin's credential changed; a type 8 whose origin's credential the
receiver does not hold is judged with none.

**Neighbours only**: types 7 to 13 travel only between neighbours; one received from a link whose peer
is not a neighbour is dropped and counted.

## Vectors

The tests carry every message above encoded with fixed keys, a fixed signature and fixed addresses,
byte by byte; a non-shortest form of each head, refused; and a type 8 whose signature was made over
another group, refused.

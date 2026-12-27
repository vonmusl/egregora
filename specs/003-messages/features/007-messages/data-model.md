# Data Model: Messages

**Feature**: `feature/007-messages` · **Plan**: [plan.md](plan.md) · **Research**: [research.md](research.md)

What each group holds for its messages, and where. Every table is bounded; the bound is named beside
it, from the group's `Limits` (L) or a constant of the protocol (C).

## A group's messages (`messages::Messages`, one per group, in `core::Group`)

| Field | What | Bound |
|---|---|---|
| `limits` | the group's `Limits`, validated when it was joined | — |
| `own` | the member's key, incarnation and next sequence | — |
| `credential` | the member's own credential | 16 KiB (C) |
| `origins` | per origin: its window, its key decompressed, its credential, its verdict | 8192 origins (L), 4 MiB of credentials (L) |
| `held` | messages checked whose origin the judge holds, in arrival order | 1024 and 1 MiB (L) |
| `contents` | the content names applied, oldest first | 8192 (L) |
| `tree` | the tree of each origin, the waits, the bodies kept | below |
| `judge` | the application's judge for the group | — |

## A window (`messages::window::Window`, per origin)

| Field | What |
|---|---|
| `incarnation` | the greatest incarnation heard from the origin |
| `top` | the greatest sequence applied in it; 0 before the first |
| `seen` | 16 words of 64 bits: which of the 1024 sequences up to `top` were applied |

`check(incarnation, sequence)` gives a verdict without changing anything; `mark` changes it, after the
signature and the judge. Refusals: `Earlier` (a lower incarnation), `Repeated`, `Late` (1024 or more
behind `top`), `Own`, `OriginsFull`; a sequence or incarnation of 0 never reaches it, for the
decoder refuses it.

## The tree (`messages::tree::Tree`, per group)

| Field | What | Bound |
|---|---|---|
| `neighbours` | per neighbour: its slot, its link, the link's class and round-trip time, whether the link is up, the greatest incarnation it showed, its requests in flight, the waits stalled on it in order | 16 (C); 32 requests (L) |
| `origins` | per origin: the eager mask (16 bits), the parent, the trial, what pins it | 8192 (L), the oldest unpinned forgotten |
| `kept` | bodies applied, to answer: the message, its size, its instant | 4096, 4 MiB, 60 s (L) |
| `names` | (origin, selector) → a kept body | as `kept` |
| `missing` | per (origin, selector): its announcers (who, asked since it last named it, how often), its deadline, the neighbour asked, the link it depends on, the neighbour it stalled on | 4096 and 1 MiB (L); 8 announcers (L) |
| `deadlines` | (instant, origin, selector), ordered | as `missing` |
| `waiting` | selector → the origins whose trees wait for it, for content names | as `missing` |

A **selector** is a message's name in its origin's tree — `(incarnation, sequence)` — or a content name.

**Actions** the tree gives the group: `Body { to, origin, message }`, `Names { to, announcement }`,
`Want { to, origin, selector, graft }`, `Prune { to, origin }`, `Gone { to, origin, selector }`,
`Lost { origin, selector }`, `Refused(reason)`.

## A link's lane (`core::links::Link`, `specs/001-links` FR-016)

| Field | What | Bound |
|---|---|---|
| `full` | whether the adapter refused a message for being full, and has not said `Ready` since | — |
| `waiting` | the messages waiting, encoded, in order | 256 and 256 KiB (001 *Limits*) |
| `names` | the announcements waiting to be framed for this neighbour | 256 and 64 KiB (L) |
| `hop` | the last hop pair received | — |

Per host (`core::Router`): the next count of the hop pair, and the greatest incarnation of each member
heard, for at most 8192 members (001 *Limits*).

## The limits (`messages::Limits`, in `Config`)

| Field | Default | Range |
|---|---|---|
| `origins` | 8192 | 64 to 65 536 |
| `eager_direct` | 16 KiB | 0 to the bound of a body |
| `eager_relayed` | 0 | 0 to the bound of a body |
| `safety_factor` | 8 | 1 to 32 |
| `safety_minimum_ms` / `safety_maximum_ms` | 50 / 1000 | 1 to 60 000, minimum ≤ maximum |
| `announcers` | 8 | 1 to 16 |
| `asks` | 32 | 1 to 128 |
| `waits` / `wait_bytes` | 4096 / 1 MiB | 64 to 65 536 / 64 KiB to 64 MiB |
| `names` / `name_bytes` | 256 / 64 KiB | 16 to 4096 / 4 KiB to 1 MiB |
| `kept` / `kept_bytes` / `keep_ms` | 4096 / 4 MiB / 60 000 | 0 to 65 536 / 0 to 64 MiB / 1 000 to 600 000 |
| `held` / `held_bytes` | 1024 / 1 MiB | 0 to 65 536 / 0 to 64 MiB |
| `credentials_bytes` | 4 MiB | 64 KiB to 64 MiB |
| `contents` | 8192 | 0 to 65 536 |

## The refusals counted (`messages::Refusals`, in `Counts`)

One count per reason: a broken signature; an origin refused by the judge; a held message dropped past
the bound; each window refusal; a frame of names over the bounds of waits; a name dropped past a
neighbour's lane; a body over the bound kept as no body; a message from a member that is not a
neighbour; a credential past the bound.

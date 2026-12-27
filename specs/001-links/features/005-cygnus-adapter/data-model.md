# Data Model: cygnus's adapter

**Plan**: [plan.md](plan.md) · **Specification**: [spec.md](../../spec.md)

Names are the Rust types the plan introduces; sizes and bounds are the specification's and the
research's.

---

## The adapter (`cygnus::Cygnus<S>`)

| Field | Holds | Bound |
|---|---|---|
| endpoint | the application's cygnus endpoint, shared (`Arc<Endpoint<S>>`) | one |
| protocol | `Protocol::Members` (default) or `Protocol::Endpoint` | — |
| events | the adapter's half of the driver's channel (`runtime::Events`) | 128 waiting (`runtime::EVENTS`) |
| links | each open link by its `LinkId`: its queue, its peer's key, what was last reported | 64 per group, as the core holds them |
| next | the next `LinkId` | — |
| tasks | the accepting task, the task following cygnus's events, a reader and a writer per link | — |

`S` is the endpoint's store (`cygnus_core::members::Store`), chosen when the program is built.

## A link (`cygnus::Link`, inside the adapter)

| Field | Holds | Bound |
|---|---|---|
| connection | the cygnus connection, admitted | one per link |
| peer | the key cygnus proved | 32 bytes |
| queue | the messages waiting to be sent | 64 messages and 256 KiB |
| reported | the round-trip time and the class last reported | — |

States: **opening** (dialed or accepted, its stream not yet there; at most 5 s on the accepting end) →
**open** (`LinkEvent::Opened` reported) → **closing** (`close` asked: the stream ends after the queue,
then the peer closes, or the adapter does after 5 s) → **closed** (`LinkEvent::Closed` reported once,
unless egregora closed it).

## The address (`cygnus::address`), version 1

| Part | Bytes | Rule |
|---|---|---|
| version | 1 | `1` |
| key | 32 | the member's Ed25519 key |
| locator, repeated | 7 or 19 | `4` + IPv4 + port, or `6` + IPv6 + port; the port big-endian |

At most 256 bytes in all ([contracts/cygnus.md](contracts/cygnus.md)). Refused when shorter than 33
bytes, of another version, with another family byte, a cut locator or a byte past the last locator.

## The path's class (`contract::PathClass`)

| Variant | From cygnus's route |
|---|---|
| `Direct` | `Route::Direct(address)` |
| `Relayed` | `Route::Relay(relay)` |

`Local` leaves the type (research R9).

## The adapter's errors (`cygnus::Error`)

| Variant | When |
|---|---|
| `NoRuntime` | the adapter is made outside a tokio runtime, which its tasks run on |
| `Address { why }` | an address that does not read as version 1, and why (`Unreadable`: `Short`, `Version`, `Family`, `Cut`, each naming where) — the dial's failure names it |

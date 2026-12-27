# Quickstart: Messages

**Feature**: `feature/007-messages` · **Plan**: [plan.md](plan.md)

## Run

Everything runs in the build image, with no route out:

```sh
mise run test                    # every test: the core's, the simulation's scenarios, cygnus's adapter
mise run clippy
sh tests/run.sh contracts
```

The success criteria SC-001 to SC-004 are scenarios of the test `groups` over the simulated network;
SC-005 is the timed test `messages_per_second`, ignored in the parallel run and run alone after it, in
release, on the reference board.

## What each scenario proves

| Scenario | Proves |
|---|---|
| `a_message_reaches_everyone` | SC-001, User Story 1: a thousand members, one message, applied once by each within two simulated seconds |
| `a_settled_tree_carries_each_body_once` | SC-002: the bodies per link of a hundred messages from one origin |
| `churn_loses_nothing` | SC-003, User Story 3: a fifth leave while ten publish; every message applied by every member that stays |
| `a_forgery_spends_nothing` | SC-004, User Story 2: a forged copy first, then the genuine one, applied everywhere; a broken signature and a refused origin reach no one |
| `a_held_origin_waits` | User Story 2, scenario 4: held, then judged again |
| `a_body_to_one_neighbour` | User Story 4 |
| `a_content_carried_once` | User Story 5 |
| `a_burst_keeps_its_links` | `specs/001-links` FR-016: a thousand messages published at once over cygnus's adapter, every link open |

## Using it

```rust
let host = Host::start(adapter, receiver, OsRandom, signer, incarnation)?;
let mut config = Config::new(group_id);
config.credential = Some(record_bytes);
let group = host.join(config, Box::new(judge)).await?;
let mut events = group.subscribe().await?;
let name = group.publish(b"hello".to_vec(), None).await?;
while let Some(event) = events.next().await {
    if let GroupEvent::Message { origin, body, .. } = event { /* … */ }
}
```

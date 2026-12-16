# Quickstart: Proving Links and Views

**Plan**: [plan.md](plan.md) · **Contracts**: [api.md](contracts/api.md), [wire.md](contracts/wire.md)

How to see, once the tasks are done, that step 0.1 does what its two specifications ask. Everything
runs on the simulated network, in the build image, with throwaway keys and no route out.

## Run

```sh
mise run test          # every contract, then the native suites
mise run clippy        # warnings as errors
mise run lint          # ShellCheck
mise run spec-status   # expect: 24 implemented and 001 FR-012 pending until cygnus-core is published; then 25
```

## What each scenario proves

| Scenario | Where | Expected | Proves |
|---|---|---|---|
| The same scenario twice from one seed, once from another | `tests/groups.rs` | the two runs from one seed give the same events at the same times | 001 SC-002 |
| An adapter lacking each required capability in turn; a link with no peer key | `runtime`, `sim`, `core::links` tests | refused, the capability named; the link closed | 001 SC-003 |
| A thousand members, ten simulated minutes | `tests/groups.rs` | under a minute on a Raspberry Pi 4 (measured: 3.9 s, release profile; the assertion holds in release runs only) | 001 SC-004 |
| A message over 64 KiB; one with broken bytes | `core::links` tests | that link closed, naming the cause; the others untouched | 001 SC-005 |
| Hellos of another group; with no version in common; never sent | `core::links` tests | each link closed with its reason | 001 User Story 4 |
| Every optional capability off | `tests/groups.rs` | the same views as with them on | 001 User Story 5 |
| Two members dialing each other at once | `core::links` tests | one link stays: the one the greater key dialed | 001 FR-007 |
| A member dialing again while its older link is still open at the other end | `core::links` tests | the newer link stays | 001 FR-007 |
| A 65th link to one group | `core::links` tests | closed and counted; the other 64 untouched | 001 FR-010 |
| A neighbour request nobody answers | `views` tests | refused after 5 s, its link closed, the next member of the reserve asked | 002 FR-004 |
| A member joins a group of a hundred through one contact | `tests/groups.rs` | a full active view within two simulated seconds | 002 SC-001 |
| A thousand members; a fifth leave and as many join over an hour | `tests/groups.rs` | everyone reachable through active links within thirty seconds of the churn stopping | 002 SC-002 |
| Samples of a settled group | `tests/groups.rs` | every active link held at both ends | 002 SC-003 |
| Two neighbours cut, on 30 seeds | `tests/groups.rs` | a full active view again within two simulated seconds | 002 SC-004 |
| A member leaves | `views` tests, `tests/groups.rs` | its neighbours replace it at once, and keep it out of their reserves | 002 User Story 5 |
| A settled group whose active views are full, left alone for a simulated hour | `tests/groups.rs` | no message sent: nothing happens on a timer | 002 FR-006 |
| Two hosts over an adapter in memory, on tokio | `runtime` tests | linked, the subscription's views first, then each change; a goodbye heard | 001 FR-004, 002 FR-009 |

## Over cygnus

Two members over cygnus on loopback (001 SC-001), with the feature `cygnus`, once `cygnus-core` is on
crates.io.

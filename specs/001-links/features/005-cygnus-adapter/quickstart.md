# Quickstart: Proving cygnus's adapter

**Plan**: [plan.md](plan.md) · **Contract**: [cygnus.md](contracts/cygnus.md)

How to see, once the tasks are done, that the adapter does what 001 FR-012 asks. Everything runs in the
build image, on loopback, with throwaway keys and no route out, on `cygnus-aws-lc`.

## Run

```sh
mise run test          # every contract, then the native suites
sh tests/native.sh test cygnus   # the adapter's tests alone, with their output
mise run clippy        # warnings as errors
mise run lint          # ShellCheck
mise run spec-status   # expect: 25 implemented, no deviation
```

## What each scenario proves

| Scenario | Where | Expected | Proves |
|---|---|---|---|
| Two endpoints that admit each other; one host dials the other | `cygnus` tests | the link open on both ends, each naming the other's proven key; the hellos agreed; the time under 200 ms | 001 User Story 1, SC-001, FR-012 |
| A message each way, then a close from one end | `cygnus` tests | every message delivered before the link closes on both ends | FR-012; `Adapter::close` |
| A dial from an endpoint that does not serve the members' protocol | `cygnus` tests | the dial fails at once, naming it | FR-012, R2 |
| Addresses written and read: the longest; another version; a cut locator; a trailing byte | `cygnus::address` tests | each refused, naming why; a written one reads back | FR-012, R3 |
| A dial whose address names no locator, the key's record in the table | `cygnus` tests | the link opens through the table | R3 |
| A link opened | `cygnus` tests | its round-trip time and its path `Direct` reported | FR-003, FR-012, R8 |
| A simulated network declaring path classes | `sim` tests | only `Direct` and `Relayed` | FR-003 (amended) |

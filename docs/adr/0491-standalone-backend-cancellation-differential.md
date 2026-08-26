# ADR 0491: Backend cancellation differential is relation-observed and fail-closed

## Status

Accepted on 2026-08-27; runner implemented, live reference parity remains HOLD.

## Context

DIFF-016 named a runner path and evidence markers, but that path delegated to a generic
implementation-required stub. Source presence could therefore be mistaken for an executable
backend cancellation observation. HTTP task cancellation alone is also insufficient: a client may
stop awaiting a response without closing the transport, while killing a local `psql` process does
not guarantee immediate termination of its sleeping PostgreSQL backend.

## Decision

- Hold an access-exclusive lock on the published read-only fixture in a separate transaction and
  observe the actual WFS relation waiter through `pg_locks`.
- Send the WFS hits request over a dedicated raw socket. After the waiter appears, abort that socket
  and require the waiter to disappear while the holder still owns its lock.
- Give the holder a bounded, probe-owned PostgreSQL application name. Terminate that backend through
  the independent observer connection during cleanup, which rolls back the transaction without
  changing fixture data.
- Release the holder only after the cancellation observation, then require a successful follow-up
  WFS request on the same server. Execute the sequence once for reference and once for candidate,
  for four externally issued requests in total.
- Require exact early status, failure, and category parity as well as all six lock-wait,
  cancellation, and recovery booleans. Any timeout or mismatch emits FAIL and creates no evidence.
- Keep credentials and connection strings in bounded environment intake and child process
  environments only; emit no endpoint or secret-bearing exception text.

## Verification

The source-closure test first rejected the former wrapper for omitting the DIFF-016 contract. The
standalone runner decision self-test and the complete differential source-closure self-test now pass.
A live probe observed a real relation lock wait and successful post-rollback recovery on both
servers. The candidate removed its waiter after disconnect. The current reference retained its
waiter after both graceful and abortive client close, so the runner emitted
`BACKEND_CANCELLATION_DIFFERENTIAL_GATE=FAIL` and no component or matrix evidence was generated.

## Consequences

DIFF-016 is now executable and distinguishes client-side cancellation, backend cancellation, and
post-failure recovery. Its current release state remains HOLD until the deployed reference
verification extension is diagnosed, corrected, restarted, and the same bounded runner passes from
clean digest-bound source. The contract and observation timeout are not weakened to manufacture
parity.

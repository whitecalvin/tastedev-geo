# ADR 0491: Backend cancellation differential is relation-observed and fail-closed

## Status

Accepted on 2026-08-27; runner implemented and clean digest-bound live parity verified.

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
  and require the waiter to disappear while the holder still owns its lock. Include the reference
  extension's explicit `X-TasteGeo-Cancellation-Probe: disconnect` opt-in header; without that
  header the extension intentionally leaves JDBC DataSources and the transport watcher untouched.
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
The first live probe observed a real relation lock wait and successful post-rollback recovery on
both servers, but the candidate alone removed its waiter. Source diagnosis then found that the
runner omitted the reference extension's explicit probe opt-in header, so its dedicated JDBC and
transport path was never armed. That failure was retained as diagnostic evidence rather than
misclassified as a reference implementation defect. After restoring the header, the same bounded
probe observed lock wait, disconnect cancellation, and follow-up recovery on both servers with exact
early status, failure, and category parity, producing four request results and a diagnostic PASS.
The result was then repeated from clean source revision
`9ea7fc4d8db9172182ec52e6e6bcb5f5da76d10e` with candidate binary digest admission enabled; all
cardinalities and detailed markers passed again.

## Consequences

DIFF-016 is now executable and distinguishes client-side cancellation, backend cancellation, and
post-failure recovery. No extension rebuild or restart is required because the deployed extension
behaved correctly once explicitly armed. The individual DIFF-016 clean digest-bound gate is
verified; the aggregate component remains HOLD for the separately tracked matrix cases and
signature. The contract and observation timeout were not weakened to manufacture parity.

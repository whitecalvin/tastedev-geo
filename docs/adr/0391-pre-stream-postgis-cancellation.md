# ADR 0391: Pre-stream PostGIS cancellation is explicit

## Status

Accepted on 2026-08-19; candidate verified, reference parity remains HOLD.

## Context

The PostGIS feature and join paths awaited `query_raw` before constructing the stream object whose
drop guard sends a PostgreSQL CancelRequest. A client disconnect while the initial query was still
blocked therefore dropped no cancellation guard. A lock-based live probe observed the backend query
remaining active after disconnect on both the reference and candidate.

## Decision

- Arm a transport-aware cancellation guard before awaiting the initial feature or join query.
- Race that query against the request cancellation token and send a CancelRequest on explicit
  cancellation.
- If the HTTP service future is dropped before a stream exists, have the guard asynchronously send
  the same CancelRequest from `Drop`.
- Verify the pre-stream cancellation with a real PostgreSQL sleeping view and with an external
  lock-wait observer that changes no schema or fixture data.

## Consequences

The candidate now removes the observed lock-wait query before the lock is released and recovers for
a follow-up request. The configured reference still leaves its backend query waiting until lock
release, so DIFF-016 remains HOLD rather than weakening the cancellation contract or calling the
shared former failure parity.

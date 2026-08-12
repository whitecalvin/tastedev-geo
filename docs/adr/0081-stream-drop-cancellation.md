# ADR 0081: Unfinished stream drop cancels datastore work

## Status

Accepted for vector and raster datastore streams.

## Context

Request cancellation was checked while polling bounded streams. Once HTTP
streaming was introduced, a client could drop the response body without another
poll, leaving a backend query or blocking file worker unaware that its result was
no longer consumed.

## Decision

`BoundedFeatureStream` and `BoundedRasterStream` cancel their shared request
token when dropped before a terminal EOF or error. Normal completed streams do
not issue cancellation.

PostGIS additionally sends its transport-policy-preserving database cancel
request from the active Tokio runtime when an unfinished row stream is dropped.
The cancel task owns no connection URL or credential text and ignores backend
detail in its public error path.

## Consequences

File-store workers and token-aware backends observe client disconnects without a
subsequent poll. PostGIS cancellation is asynchronous and best effort at drop;
long-running live cancellation and connection-reuse timing remain release-gate
evidence rather than being inferred from the unit contract.


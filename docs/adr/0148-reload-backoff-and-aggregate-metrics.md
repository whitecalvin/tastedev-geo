# ADR 0148: Reload retries back off and expose aggregate outcomes

## Context

Retrying a persistent data-directory reload failure every fixed settle interval could consume
continuous filesystem, parser, and datastore resources. The operational metrics endpoint also had
no way to distinguish attempted, successful, and failed atomic reloads.

## Decision

Apply exponential retry delay after consecutive failures, starting at the configured settle time
and capping the exponent at five. Successful publication resets the failure count immediately.
Duration multiplication is checked and saturates to the maximum duration rather than wrapping.

The concrete data-directory reload trigger maintains saturating process-local attempt, success,
and failure counters under its existing serialized gate. Its trait exposes only an optional fixed
aggregate snapshot. `/metrics` publishes three label-free Prometheus counters and never includes a
path, endpoint, generation, error body, catalog value, or credential.

## Consequences

Persistent invalid state cannot drive reload attempts faster than the capped backoff schedule, and
operators can alert on aggregate failures without sensitive or unbounded labels. Counters reset on
process restart and do not replace durable external monitoring. Backoff is process-local; jitter,
cross-process coordination, detailed failure classes, and an approved alert threshold remain
pending.

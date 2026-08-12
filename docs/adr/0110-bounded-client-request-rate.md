# ADR 0110: Bounded per-client request rate

## Status

Accepted for the core server profile.

## Decision

Every non-health request with connection metadata is counted in a fixed window keyed by the client
IP resolved through the trusted-proxy policy. The default permits 120 requests per second for each
client and retains at most 10,000 clients. Exceeding the request count or client-state capacity
returns 429 with `Retry-After`. Poisoned state fails closed. Expired entries are reclaimed before a
capacity rejection.

`/health/live` and `/health/ready` bypass rate accounting, while OGC, REST, admin, and metrics
requests share it. A validated library policy can replace the defaults without disabling bounds.

## Consequences

One process has bounded request-rate state and limits obvious per-source floods before acquiring a
global concurrency permit. Fixed windows can permit boundary bursts, addresses behind NAT share a
budget, and replicas do not coordinate. Production deployments therefore still require a trusted
distributed edge limiter and workload-specific tuning evidence.

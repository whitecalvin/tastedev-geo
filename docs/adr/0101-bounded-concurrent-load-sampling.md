# ADR 0101: Bounded concurrent load sampling

## Status

Accepted as measurement tooling; release-scale measurements remain pending.

## Context

The initial safe HTTP sampler executed requests sequentially. It could verify endpoint and response
bounds but could not reproduce representative concurrent reference/candidate load.

## Decision

- Add an explicit concurrency argument bounded to 1–256 and no greater than total requests.
- Allocate request indices atomically across scoped workers so the total remains exact.
- Share the connection-pooled client, retain per-request response/time bounds, and collect only
  latency and success state in bounded memory.
- Fail closed if workers do not terminate or result cardinality differs from the requested count.
- Include declared concurrency in non-secret JSON output and require identical measurement policy
  for reference and candidate.

## Evidence

Argument regressions reject zero, excessive, and request-exceeding concurrency. A loopback HTTP
regression runs 20 requests with four workers and proves exact cardinality with zero errors. The
compat-tests binary passes all-target clippy with warnings denied and its three tests pass.

## Consequences

The tool can produce repeatable concurrent latency/error samples without recording endpoints,
headers, or bodies. Server RSS collection, warm-up orchestration, release-duration runs, host
isolation, and fault injection remain separate evidence and keep the performance gate on HOLD.

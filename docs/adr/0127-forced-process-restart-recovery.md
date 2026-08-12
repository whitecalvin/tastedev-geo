# ADR 0127: Forced process restart recovery uses an owned isolated candidate

## Context

The fault profile requires observable process-restart recovery without stopping an unrelated
service or persisting credentials. A short local rehearsal is useful wiring evidence, but it is
not representative endurance or orchestrator evidence.

## Decision

Start an isolated candidate child process and generate a reader bearer credential only in parent
memory and the child environment. Verify an authenticated WMS capabilities response, forcibly stop
only that owned child, observe its exit, start a replacement with the same bounded configuration,
and wait for readiness. Measure the stop-to-ready interval in microseconds and require the post-
restart capabilities body to be byte-identical to the pre-restart body.

Serialize only the scenario name, recovery duration, exit/readiness/integrity booleans, schema
version, and `release_evidence: false`. Do not serialize process identifiers, paths, endpoints,
headers, response bodies, or credentials.

## Consequences

The local candidate can recover readiness after a forced process replacement while preserving the
read-only capabilities result. This does not prove graceful signal draining, concurrent workload
continuity, durable mutation recovery, database/network/disk/cache fault recovery, OCI or
orchestrator restart behavior, reference parity, or an approved recovery SLO.

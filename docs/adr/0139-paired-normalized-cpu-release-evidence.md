# ADR 0139: Release evidence pairs normalized CPU utilization

## Context

Candidate-only CPU time cannot prove efficiency relative to GeoServer, and raw CPU time is not
comparable when observation duration or available processor capacity differs.

## Decision

Require positive process CPU time and logical processor count for reference and candidate over the
same sample durations already used for throughput evidence. Reject CPU time greater than wall-clock
duration multiplied by logical processors. Normalize utilization as integer basis points and enforce
both an absolute candidate ceiling and a reference-relative regression ceiling with overflow-safe
integer arithmetic. Emit aggregate utilization and regression values only.

## Consequences

Evidence collection must use equivalent CPU quotas and identical process-accounting scope. A host
logical processor count is not a substitute for an effective cgroup/job quota. Existing
candidate-only smoke remains diagnostic, and the release performance gate stays HOLD until paired
controlled-host measurements and approved CPU SLOs exist.

# ADR 0133: Release evidence requires workload diversity and process continuity

## Context

Release evidence schema 1 could pass when duration, request count, latency, RSS, and fault limits
were met, even if every request used one workload or the candidate restarted between checkpointed
segments. Those omissions could overstate mixed-service and uninterrupted endurance evidence.

## Decision

Require release evidence schema 2. Policy now declares `minimum_workload_count` and
`maximum_candidate_process_starts`; evidence declares `candidate_process_starts` and a workload
manifest. Each row has a unique bounded identifier plus request/error counts; identifiers accept
only ASCII alphanumeric, dot, underscore, and hyphen so URLs cannot be embedded. Row totals must
exactly equal raw latency cardinality and aggregate errors. Zero values and unknown fields are
invalid. Too few workloads is HOLD.
More process starts than policy permits is FAIL and is evaluated before completeness so a resumed
run cannot become release evidence merely by accumulating duration and samples.

Include both observed fields in the aggregate report. Reject schema 1 at the CLI instead of silently
defaulting missing proof. Preserve the existing error, latency, RSS, fault, request-count, duration,
and recovery ordering.

ADR 0134 further requires paired reference/candidate raw samples and per-workload counts; the
manifest described here is therefore not candidate-only.

## Consequences

An approved policy can require four core workloads and exactly one candidate process for 24-hour
endurance. Existing schema-1 inputs must be regenerated. This still does not prove reference resource
parity, host isolation, concurrency, workload distribution, approved thresholds, or artifact
provenance; those remain separate evidence requirements.

# ADR 0134: Release performance evidence is paired with the reference

## Context

Absolute candidate latency limits alone cannot prove the project goal of avoiding performance
regression relative to GeoServer. A candidate-only report could pass even when the reference was
materially faster, or when the two servers received different request distributions.

## Decision

Extend release evidence schema 2 with raw reference latency samples and reference errors. Every
workload manifest row carries equal nonzero reference/candidate request counts plus independent
error counts; row totals must exactly equal each raw sample vector and aggregate error count. The two
global raw vectors must have equal cardinality and remain capped at ten million samples each.

Policy declares maximum p95 and p99 candidate regression in integer basis points in addition to
absolute candidate latency thresholds. Compute both servers' nearest-rank percentiles from raw
samples and calculate regression with u128 intermediate arithmetic. A faster or equal candidate has
zero regression; a positive candidate latency against a zero reference is maximal regression.
Reference and candidate error thresholds, absolute candidate latency, comparative regression, RSS,
process continuity, and fault recovery all fail closed. Report schema 2 includes both percentile
sets, both error/count values, and observed regression basis points.

## Consequences

Release evidence now proves paired sample cardinality and directly evaluates reference-relative
latency. It still requires an approved regression allowance and controlled same-host/resource,
warm-up, order-randomization, concurrency, and workload-distribution methodology. Reference CPU/RSS
and throughput comparison remain separate required evidence.

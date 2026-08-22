# ADR 0413: Materialize rollout control details in signed component artifacts

- Status: accepted
- Date: 2026-08-22

## Context

The initial rollout component producer signed an input digest and aggregate sample/recovery counts.
It did not materialize stage observation digests, mismatch/error/security counters, rollback trigger
and restored-image evidence, readiness/state outcomes, or both state digests. Independent review of
the signed component therefore depended on a detached input file.

## Decision

After the strict production rollout gate accepts the bounded input, materialize the complete shadow,
canary, automatic rollback, and state-integrity observations plus their applicable policy thresholds
into the four fixed check artifacts. Before publishing, parse those artifacts and compare every
nested observation and critical threshold back to the same typed input snapshot.

## Consequences

The component signature now commits to the actual rollout controls rather than aggregate counters
and a dangling digest. Synthetic omission and exact-binding tests pass, but they do not replace real
production traffic, automatic rollback, or independent component signing.

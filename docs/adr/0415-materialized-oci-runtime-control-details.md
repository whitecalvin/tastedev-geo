# ADR 0415: Materialize OCI runtime control details

- Status: accepted
- Date: 2026-08-22

## Context

The initial OCI runtime component producer signed the typed input digest and aggregate runtime,
mount, read/write, and shutdown values. Its six fixed artifacts did not retain the accepted
immutable-image, non-root, read-only-root, network hardening, mount integrity/restart, health, and
termination controls or the policy thresholds that made those observations sufficient.
Independent inspection therefore depended on a detached input file.

## Decision

Materialize every accepted OCI policy and evidence field into the six fixed check artifacts. Keep
source, candidate image, runtime archive, and deployment identity in the common binding; distribute
the observation, hardening controls, mount controls, counters, health/termination results, and
minimum/maximum policy values according to each check. Before publication, compare the complete
detail projection back to the same typed input snapshot accepted by the Rust gate.

## Consequences

The signed component commits to the actual production-equivalent controls rather than only summary
values and a dangling digest. Synthetic omission and exact-binding tests do not replace production
OCI observations, a component signature, or independent verification.

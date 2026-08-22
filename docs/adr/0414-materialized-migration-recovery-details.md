# ADR 0414: Materialize migration and recovery operation details

- Status: accepted
- Date: 2026-08-22

## Context

The initial migration component producer signed the typed input digest and aggregate item counts,
restore/rollback duration, and observed RPO. It omitted each operation's observation digest, error
and integrity result, source read-only/isolated-target controls, and the applied RTO/RPO policy.
Independent inspection therefore depended on a detached input file.

## Decision

Materialize the complete migration, backup, restore, and rollback observations plus the source
read-only, isolated-target, minimum cardinality, maximum RTO, and maximum RPO controls into the five
fixed check artifacts. Before publication, compare all operation objects and critical policy values
back to the same typed input snapshot accepted by the Rust gate.

## Consequences

The signed component commits to the actual operation observations instead of only aggregates and a
dangling digest. Synthetic omission and exact-binding tests do not replace production migration,
backup, restore, rollback, RTO, or RPO evidence.

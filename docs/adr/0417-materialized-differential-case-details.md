# ADR 0417: Materialize differential case and policy details

- Status: accepted
- Date: 2026-08-22

## Context

The initial differential component retained matrix and known-difference digests, aggregate case and
request counts, case identifiers, and PostGIS parity totals. It did not retain the complete matrix
case contracts, per-case observed request cardinality, the DIFF-016 cancellation contract, or the
approved/pending/resolved policy records. Independent inspection therefore depended on detached
matrix and policy files.

## Decision

Materialize the complete sorted matrix case records and matching per-case execution counts in the
core-services artifact. Repeat the exact DIFF-016 contract and execution record in the cancellation
artifact. Materialize the complete known-difference policy records and profile in the policy artifact.
Before publication, compare those nested projections exactly to the immutable documents and observed
execution accepted by the release qualification.

## Consequences

The signed component commits to individual compatibility contracts and policy dispositions rather
than only aggregates and dangling digests. Raw runner output and environment values remain excluded.
Synthetic tests do not replace a clean-source live differential qualification or component signature.

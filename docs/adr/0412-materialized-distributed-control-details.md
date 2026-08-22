# ADR 0412: Materialize distributed control details in signed component artifacts

- Status: accepted
- Date: 2026-08-22

## Context

The initial distributed component producer retained the typed input digest and aggregate PASS
report, but its five signed check artifacts contained only aggregate counters. Node identities,
failure-domain evidence, identity and edge observations, shared-state results, injected failures,
partition recovery, and rollback details were not themselves materialized in the immutable check
set. A detached input digest was insufficient for independent inspection without the original file.

## Decision

After the strict Rust gate accepts the original schema-2 input, parse that same snapshotted file and
materialize each relevant policy and observation into its fixed check artifact:

- node inventory and failure domains in `node-independence`;
- per-node identity/edge counters and revocation in `identity-edge`;
- complete shared-state observations in `shared-state`;
- per-node safe reads plus node-failure and partition recovery in `failure-partition`;
- the expected previous image and complete automatic rollback observation in
  `automatic-rollback`.

The producer compares the materialized details back to the typed input before publishing output.

## Consequences

The signed component report now commits to the actual control observations, not only a dangling
input digest and aggregates. Synthetic self-tests prove omission detection and exact detail binding;
they still do not satisfy production `DIST-001`.

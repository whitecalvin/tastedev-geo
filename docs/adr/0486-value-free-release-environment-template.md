# ADR 0486: The release environment template contains names and no values

## Context

The current operator environment is missing release inputs, while publishing example endpoints,
credentials, tokens, or connection strings would violate the release evidence boundary. An informal
list in status prose could drift from the executable preflight profiles or accidentally acquire a
real value when copied between machines.

## Decision

Add `docs/release.env.example` with exactly the 12 names required across differential, independent
OGC verification, and independent component verification. Every assignment is empty. Operators copy
and populate it only in their approved untracked location; the repository template is never itself
an input or evidence artifact.

Add `tools/test-release-environment-template.ps1` to require a bounded regular file, the exact unique
name set, and assignments whose right-hand sides are empty. Link the compatibility matrix and
canonical feature inventory to the template and run the contract in the bounded pull-request fast
job.

## Consequences

Environment restoration now starts from a deterministic name set without inventing or disclosing a
value. The template cannot establish path access, connectivity, identity equivalence, or signature
trust. The live gates remain HOLD until an operator-owned populated environment passes the secret-safe
preflight and subsequent external observations.

# ADR 0431: Materialized bundle write fidelity

- Status: accepted
- Date: 2026-08-22

## Context

The immutable bundle assembler bounded and double-hashed every source while copying, compared that
source digest with the acceptance binding, and synced the destination. It did not hash the bytes
actually materialized at the destination. It also synced `final-bundle.json` without rereading its
canonical bytes. Storage faults or concurrent destination mutation could therefore survive until a
later final-verifier run while the assembler announced readiness.

## Decision

After syncing each artifact, close its write handle, run the shared two-pass bounded digest through
the destination path, and require equality with the verified source digest. After syncing the final
canonical JSON, close it, reread it with the shared bounded reader, and require exact byte identity.
Keep create-new semantics and remove the complete output directory on any assembly error. Fix both
required calls in source wiring as `SUPPLY-030`.

## Consequences

Assembler readiness now proves source binding and materialized write fidelity for opaque and
structured outputs. The additional sequential reads are acceptable for one-time release assembly.
Later signed immutable storage and the independent final verifier remain required; this local check
does not create production observations, component signatures, or a final acceptance report.

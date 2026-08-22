# ADR 0436: Final bundle identity-safe cleanup

- Status: accepted
- Date: 2026-08-22

## Context

Final bundle materialization handled directory-tree sync inside the successful match arm. A sync
failure returned immediately and bypassed the failure cleanup. Other materialization failures used
unconditional recursive deletion by output path, so a directory replacement between creation and
cleanup could cause deletion of a directory the assembler did not create.

## Decision

Capture the operating-system identity of the output directory immediately after create-new. Combine
materialization, complete directory-tree sync, and a final output-identity check into one result
before READY. Route every failure through one cleanup that recursively removes the output only when
the current path still has the created identity, then flush the parent directory. Preserve a missing
or different replacement path. Register failure routing as `SUPPLY-042` and replacement preservation
as `SUPPLY-043`.

## Consequences

Directory-sync failure can no longer bypass the assembler failure path, and observed directory
replacement is not recursively deleted. A successful READY is additionally bound to the created
output identity after the durable tree flush. This does not synthesize a final bundle, signature,
production observation, or final acceptance result.

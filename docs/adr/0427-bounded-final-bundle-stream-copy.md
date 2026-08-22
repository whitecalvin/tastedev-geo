# ADR 0427: Bound final bundle stream copying

- Status: accepted
- Date: 2026-08-22

## Context

The final acceptance bundle assembler validated each source artifact's initial size but streamed it
to staging until EOF. If a source grew after that check, the assembler eventually detected a length
or digest mismatch, yet it could first read and write beyond the 128 MiB per-artifact ceiling.

## Decision

Pass the per-artifact ceiling into both copy/hash passes. Track bytes with checked arithmetic and
reject a read that would cross the ceiling before hashing or writing that chunk. Reject a zero
ceiling. Keep the existing initial/final length checks, second-pass digest comparison, create-new
destination, sync, and whole-output cleanup on assembly error. Register a regression that supplies
nine bytes under an eight-byte ceiling and proves the destination never exceeds the ceiling as
`SUPPLY-024`.

## Consequences

Concurrent source growth can no longer expand staging output beyond the declared artifact limit.
The final assembler remains HOLD until every actual signed component and external measurement is
present; this boundary creates no artifact or release evidence by itself.

# ADR 0424: Bound and preserve local rollout decisions

- Status: accepted
- Date: 2026-08-22

## Context

The local shadow/canary rollout CLI followed input paths without a size or regular-file ceiling and
wrote advance, rollback, and hold decisions with overwrite semantics. An oversized or replaced
input could reach deserialization, and a later rehearsal could erase an earlier diagnostic decision.

## Decision

Accept only a stable, non-empty, non-symlink regular input of at most 1 MiB. Read it from one open
handle and require its length to remain unchanged. Preserve every requested decision report with
create-new, complete-write, and file-sync semantics; reject an existing destination. Unlike final
release evidence, rollback and hold are intentionally retained because this CLI records local
operational decisions. Register these contracts as `SUPPLY-018` and `SUPPLY-019`.

## Consequences

Each local rollout decision comes from one bounded evaluation and cannot silently replace earlier
diagnostics. Console output and exit codes remain unchanged. This does not prove a production
rollout, create signed evidence, or satisfy any external release gate.

# ADR 0394: Separate endurance start headroom and runtime floor

## Status

Accepted

## Context

Revision 4 ran for 65,400 seconds with zero reference and candidate errors, valid
cardinality, preserved readiness, and no candidate RSS growth. It stopped because
host free memory reached 4,015 MiB, below the 4,096 MiB runtime floor. The run had
started with 15,494 MiB free, so using only the runtime floor as the start preflight
did not reserve enough headroom for unrelated host processes over 24 hours.

## Decision

The endurance runner has two independent, fail-closed memory controls:

- `MinimumStartFreeMemoryMiB` is checked before evidence cleanup or candidate start
  and is persisted in every checkpoint.
- `MinimumFreeMemoryMiB` remains the continuously sampled runtime floor.

Resume compatibility binds both values. Release-intent revision 4 runs use a
16,384 MiB fresh-start minimum and a 4,096 MiB runtime floor. A failed run is never
resumed or automatically restarted; its checkpoint and classification are retained.

## Consequences

The higher start requirement reduces the risk that ordinary host memory growth
invalidates a nearly complete run. It does not prove memory stability by itself:
the runtime floor remains authoritative, and any violation still prevents summary
creation and release-evidence promotion. Updating a Windows scheduled task may
require the stored task account credential and therefore remains an explicit
operator action when unattended credentials are unavailable.

The checked-in scheduled-task updater accepts only a `PSCredential` or an interactive
credential prompt, verifies that its identity matches the existing task principal, and never
starts the task. Its default mode is a read-only audit, making the required mutation explicit.

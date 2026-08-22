# ADR 0422: Persist only bounded PASS release evidence

- Status: accepted
- Date: 2026-08-22

## Context

The aggregate performance, endurance, and fault gate wrote its report whenever `--output` was
provided, including HOLD and FAIL decisions, and used overwrite semantics. It also read the raw
release evidence without the 128 MiB structured-artifact ceiling enforced by final acceptance.
That allowed incomplete or failed output to look like a preserved release report and allowed an
unbounded or non-regular input before typed evaluation.

## Decision

Read release evidence only from a non-empty, non-symlink regular file no larger than 128 MiB and
require the open file length to remain stable through the read. Persist a report only for PASS,
using create-new, complete-write, and file-sync semantics. HOLD and FAIL retain their exit codes and
console decision but never create or modify the requested output. Reject overwrite of an existing
PASS report. Register the persistence and bounded-input regressions as `SUPPLY-014` and
`SUPPLY-015`.

## Consequences

An output file from this gate now unambiguously represents a newly evaluated PASS and cannot erase
previous evidence. This change does not synthesize the missing 86,400-second measurements or make a
short/local summary release eligible; actual policy-complete evidence remains required.

# ADR 0585: Scope guarded OGC candidate output by source revision

## Status

Accepted on 2026-09-21.

## Context

The guarded builder used one fixed `.runtime/ogc-final-seven-candidate` directory. That directory
contains the preserved Attempt 50/52 candidate and binding. A corrected candidate build would either
fail its zero-state admission or require deleting or overwriting historical evidence.

## Decision

- A fresh guarded build derives its output directory from the complete expected source commit:
  `.runtime/ogc-final-seven-candidate-<40-hex-source-commit>`.
- The derived path is recorded in self-test output and the source-bound build binding.
- Existing candidate directories are never moved, deleted, overwritten or treated as zero-state for
  another revision.
- `CreateNew` evidence writes, clean-HEAD validation, one-job locked/offline release build, build
  count one and official-suite count zero remain unchanged.
- Packaging resume and binding repair operate only on the same revision-derived directory.

## Consequences

The next approved build can start from a true zero-state output without mutating the preserved old
candidate. A revision cannot silently reuse another revision's target, binary, logs or binding. This
change is qualification orchestration only and does not require an application rebuild until the
separately approved guarded builder is invoked.

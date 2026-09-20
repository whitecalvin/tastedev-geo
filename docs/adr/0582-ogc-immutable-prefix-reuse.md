# ADR 0582: Reuse immutable OGC PASS prefixes

## Status

Accepted on 2026-09-20.

## Context

Attempt 50 used candidate source `b7ee4f716657e377f19c4648353cde2d631a0173` and candidate SHA-256
`53d40dfd7745f71e4e92313e6437a2a6ee09036d64b1a82c65a2f52c4d2396e8`. WMS 1.1,
WMS 1.3, WFS 1.0 and WFS 1.1 passed their fixed zero-skip cardinalities. WFS 2.0 then
received the wrong catalog and stopped the ordered run. The old runner could only start all seven
suites again, so a qualification defect after a valid prefix created unnecessary repeat executions.

## Decision

- A failed attempt remains immutable and non-resumable.
- A new zero-state execution may import only the completed PASS prefix from a preserved failure
  checkpoint. Import is evidence reuse, not process or fixture resume.
- Admission requires the exact candidate source commit and binary digest, the exact ordered suite
  prefix, current suite pins, fixed cardinalities, authentication identity, zero-error verdict and
  matching EARL and CTL summary digests.
- Imported directories are copied into new staging and revalidated after copying. The final aggregate
  records the source checkpoint digest, old qualification revision, reused count, first newly
  executed suite and executed count.
- Attempt 50 contributes exactly four imported suites. Only WFS 2.0, WMTS 1.0 and WCS 1.0 remain
  executable. A count mismatch fails closed.

## Consequences

The application is not rebuilt for qualification-only changes. Previously passed official suites
are not repeated, while a final seven-suite aggregate remains possible without weakening any
cardinality or digest rule. Failure in the suffix preserves a new checkpoint and does not authorize
an automatic retry.

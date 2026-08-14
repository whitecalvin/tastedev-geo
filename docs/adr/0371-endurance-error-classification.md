# ADR 0371: Endurance errors have fixed non-secret classifications

## Context

Three long reference/candidate runs each observed a single reference WMS error, while an identical
100-request WMS probe and a 600-second four-service qualification had no errors. Workload revision
2 recorded only aggregate and per-workload error counts, so a failed run could not distinguish an
HTTP status failure, media-type mismatch, or transport exception without retaining sensitive
request or response material.

## Decision

Advance the endurance workload revision to 3. For every workload and for reference and candidate
independently, record fixed counters for `status`, `media`, and `transport` failures. Exactly one
category is incremented for each failed request. Checkpoint writes and resume reject any row whose
category sum differs from its error count; workload and aggregate cardinality checks remain in
force. Do not serialize status values, exception text, URLs, headers, bodies, paths, or credentials.

Use the same bounded 120-second cold-start ceiling already established for configured candidate
capture when running the local instrumentation rehearsal. This changes only readiness waiting, not
request success criteria, error policy, pacing, or duration.

## Consequences

Future failed long runs identify a stable failure class without disclosing environment details.
The local instrumentation proves a zero-error paired run and classifies a forced reference outage
as exactly three transport errors, with no residual listeners. Revision 2 checkpoints cannot resume
under revision 3 and remain failed historical evidence.

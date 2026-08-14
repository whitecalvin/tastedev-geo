# ADR 0371: Endurance errors have fixed non-secret classifications

## Context

Three long reference/candidate runs each observed a single reference WMS error, while an identical
100-request WMS probe and a 600-second four-service qualification had no errors. Workload revision
2 recorded only aggregate and per-workload error counts, so a failed run could not distinguish an
HTTP status failure, media-type mismatch, or transport exception without retaining sensitive
request or response material.

## Decision

Advance the endurance workload revision to 4. For every workload and for reference and candidate
independently, record fixed counters for `status`, `media`, and `transport` failures. Exactly one
category is incremented for each failed request. Checkpoint writes and resume reject any row whose
category sum differs from its error count; workload and aggregate cardinality checks remain in
force. For the latest failure only, record the fixed kind and, for an HTTP response, its numeric
status, syntactically bounded base media type, and body SHA-256. Transport errors have null response
fields. Never serialize exception text, URLs, full headers, bodies, paths, or credentials.

The release default is zero reference and candidate errors. Persist the invalidating pair and its
safe diagnosis atomically, then stop as soon as either cumulative total exceeds its configured
budget. Nonzero budgets exist only for explicit instrumentation such as one-error recovery and the
three-error reference-outage classification. The budget and workload revision are resume-bound.

Use the same bounded 120-second cold-start ceiling already established for configured candidate
capture when running the local instrumentation rehearsal. This changes only readiness waiting, not
request success criteria, error policy, pacing, or duration.

## Consequences

Future failed long runs identify a stable response fingerprint without disclosing response content
and do not waste the remaining soak duration after zero-error acceptance is impossible. The local
instrumentation proves a zero-error paired run, one injected transport failure followed by recovery,
and a forced reference outage as exactly three transport errors, with no residual listeners. A
separate default-budget E2E stops on the first injected error and preserves its checkpoint. Earlier
revision checkpoints cannot resume under revision 4 and remain failed historical evidence.

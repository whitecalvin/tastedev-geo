# ADR 0145: Cache write failures are observable and recoverable

## Context

Cache lookup failures were observable, but rejected or failed publications were not. Quota
exhaustion therefore produced a fail-closed WMTS error without a distinct operational counter or a
release evidence field.

## Decision

Count every failed public `put` in a saturating process-local write-error counter, separate from
lookup errors and successful writes. Export a label-free Prometheus counter. In paired release
evidence, compute write-error basis points as failed attempts divided by successful plus failed
attempts and apply the policy independently to reference and candidate.

Extend the isolated live WMTS rehearsal with an aggregate quota that admits the payload limit but
not the entry header. Require stable HTTP 400 `NoApplicableCode` without path disclosure, no partial
entry, zero writes, and one write error. Restart the same empty root with sufficient quota and
require readiness, byte-identical output, one successful write, zero write errors, and bounded
occupancy.

Also reuse the probe's opaque layer-directory digest only in memory to place a one-byte regular file
where the cache needs a directory. In the same process, require the first request to fail with the
same non-disclosing error, no partial tile, and one write error. Remove only that validated isolated
blocker and require the next request to publish byte-identical content, with one cumulative write
and one cumulative write error. Never serialize the digest or blocker path.

## Consequences

Operators can distinguish read-path cache errors from publication failures. Counters reset on
restart, so evidence must retain lifecycle boundaries. The quota scenario does not replace actual
filesystem permission, device-full, read-only mount, multi-process, or distributed failure tests.

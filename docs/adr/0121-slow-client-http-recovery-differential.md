# ADR 0121: Slow-client HTTP recovery is separated from backend cancellation parity

## Context

The previous differential case combined several independently observable properties: a client that
stops reading, connection disposal, subsequent service recovery, request deadlines, concurrency
permit release, and datastore cancellation. Public HTTP access can prove the first three on both
servers, but it cannot prove the reference server's internal query cancellation or exact timing.

## Decision

Run the same WFS GeoJSON request four times against reference and candidate. For each response,
require successful headers and media type, consume one byte, pause without consuming the body, and
dispose the response. Then require a successful WFS capabilities request on the same client. Keep
the count bounded and use no credentials or environment values in output.

Retain backend cancellation, total timeout, concurrency release, and disconnect timing as a separate
pending differential case that requires equivalent server-side instrumentation. Candidate-only TCP
and cancellation-token regressions remain security evidence, not reference parity evidence.

## Consequences

The live matrix now proves that both HTTP services survive a bounded sequence of slow-reader
disconnects and accept a follow-up request. It does not claim that their backend work terminates at
the same instant or consumes the same resources, so the aggregate release gate remains on hold.

## Current evidence

The configured reference was revalidated after its catalog became available to anonymous WFS
reads. Four bounded slow-reader/disconnect requests completed and both services accepted the
follow-up capabilities request, producing `CAPTURE_COUNT=4` and
`SLOW_CLIENT_HTTP_RECOVERY_GATE=PASS`. DIFF-013 is therefore current live evidence; DIFF-016 remains
pending because equivalent server-side cancellation and permit instrumentation is unavailable.

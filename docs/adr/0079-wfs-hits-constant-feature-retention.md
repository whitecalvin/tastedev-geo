# ADR 0079: WFS hits uses constant feature retention

## Status

Accepted for the core read profile. This does not complete HTTP response streaming.

## Context

`GetFeature` previously retained every validated feature before producing a
`resultType=hits` response, even though that response contains only the matched
count. The datastore stream itself is bounded and cancellable, but retaining the
features made the hits path consume memory proportional to the result count.

## Decision

The executor validates each streamed feature and increments a checked counter.
For `resultType=hits`, it does not retain the feature. Counter overflow and the
encoded response limit fail closed with the existing output-limit error.

Normal GeoJSON, CSV, and GML responses still retain features before encoding.
They remain protected by query and output limits, but they are not claimed as
true bounded-memory HTTP streaming.

## Consequences

- Hits requests retain a constant number of feature objects.
- Schema validation, cancellation, and datastore errors are still observed.
- A later change must introduce incremental format encoders and an HTTP body
  stream with a defined policy for errors after headers have been committed.


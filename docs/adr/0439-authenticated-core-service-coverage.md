# ADR 0439: Authenticated core-service differential coverage

## Status

Accepted.

## Context

DIFF-015 declared the `OWS/WMS/WFS/WMTS/WCS/REST` service scope, but its executable request
manifest contained only WMS, WFS, and REST. Reader and administrator identities therefore produced
six authorization decisions, while authenticated WMTS and WCS behavior was inferred from anonymous
coverage rather than observed with the same identity pairs. The newly added capabilities structural
comparator made that gap directly testable.

## Decision

The authenticated role manifest contains five requests per identity:

- WMS, WFS, WMTS, and WCS `GetCapabilities`; and
- the REST workspace collection authorization boundary.

The runner requires ten exact status/base-media authorization decisions and applies the structural
capabilities comparator to all eight successful OGC documents. A missing service response, a
different request order or cardinality, or any structural comparison failure prevents the existing
aggregate PASS marker.

DIFF-015 records ten requests and the complete differential matrix records 76 requests. Component
self-tests derive case count, request count, IDs, and per-case results from the accepted matrix
instead of repeating a numeric total that could drift from the contract.

## Consequences

The same-identity component can no longer claim the declared core-service scope using only WMS and
WFS observations. Existing six-request live evidence remains historical and does not satisfy the
new contract. A fresh clean immutable-source run with distinct reader and administrator identities
must produce all ten decisions and eight structural comparisons before signed release evidence can
be assembled. ADR 0440 additionally binds the complete request contract and execution case into the
signed `same-identity` artifact.

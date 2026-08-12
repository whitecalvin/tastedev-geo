# ADR 0080: WFS GeoJSON and CSV HTTP streaming

## Status

Accepted for GeoJSON and CSV. GML response streaming remains incomplete.

## Context

The datastore API returned a bounded asynchronous feature stream, but the WFS
executor collected all feature objects and the server response model accepted
only a byte vector. Large responses therefore retained both decoded features
and the encoded document before the HTTP body was committed.

GeoJSON object key order is not significant, so matched and returned counts can
be emitted after the feature array. CSV has no leading count field. WFS GML
places exact count attributes on the opening collection element, which cannot be
known from a generic single-pass datastore stream without a second query or a
buffer.

## Decision

- GeoJSON emits a prefix, one validated feature per chunk, and a suffix carrying
  exact `numberMatched` and `numberReturned` values.
- CSV emits its header and then one validated feature row per chunk.
- Every chunk is charged to one checked response-byte budget before emission.
- Schema, projection, filter, and capability errors are resolved before headers.
  A datastore, validation, cancellation, or output-limit error after the prefix
  terminates the HTTP body without emitting the failing chunk.
- Request metrics and events are deferred until stream EOF. Clean EOF records
  success, a late stream error records server failure, and a body dropped before
  termination records client-aborted status 499. Each path records exactly once.
- GML and hits continue through their existing exact buffered/count paths. Hits
  retains only a checked count as established by ADR 0079.

## Consequences

GeoJSON and CSV no longer retain the full feature collection or encoded body in
memory. A late error results in a deliberately incomplete document with HTTP
status already committed; clients must treat body decode failure as request
failure. Exact single-pass GML streaming remains follow-up work.

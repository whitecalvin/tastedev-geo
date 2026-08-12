# ADR 0248: GetFeatureWithLock atomically leases a bounded multi-query page

## Context

The shaped `GetFeatureWithLock` profile still accepted exactly one Query. WFS 2.0 clients can use
multiple queries, including different feature types and namespaces, and expect one lock token and
one FeatureCollection rather than independent partially acquired responses.

## Decision

The authorized parser accepts one to the configured maximum number of Query elements. Root
`startIndex` and clamped `count` apply once to the query-order aggregate, while projection, filter,
and sort remain local to each Query. The executor requests only the bounded remaining prefix from
each paging-capable store, consumes every returned stream to its terminal state, and enforces one
aggregate scan ceiling. It rejects duplicate `(type, raw feature ID)` keys across queries.

Every selected key across all types is acquired in one backend ALL/SOME operation. The same query
sequence and aggregate page are rebuilt after acquisition. ALL requires the complete selected ID
set to remain identical; SOME requires every acquired ID to remain present and returns only those
currently matching features. Any query, validation, partition, revalidation, or serialization
failure cleans the new token through the bounded release path.

The GML 3.2 serializer emits one FeatureCollection with one lockId, aggregate counts, and every
selected feature namespace declared on the root. Each group retains its own projected schema and
feature prefix. Reserved or conflicting namespace prefixes fail closed.

## Consequences

Cross-type ALL and SOME tests prove atomic ownership and preservation of another owner's conflict.
Duplicate cross-query IDs and aggregate offset-plus-count above the request ceiling are rejected.
An authenticated HTTP test proves that two disjoint Query elements share one token and response.

Joins, stored queries, resolve semantics, alternative output formats, non-cooperating writers,
insert phantoms, durable release-intent reconciliation, and live reference/PostGIS evidence remain
pending. ADR 0249 adds the separately bounded single-query KVP request profile.

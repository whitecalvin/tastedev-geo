# ADR 0257: WFS XML POST multi-query reuses the bounded query-set executor

## Context

ADR 0256 implemented ordered WFS 2.0 KVP query sets, but the shared read XML parser still rejected a
second ad-hoc `Query`. WFS XML encodes query-local projection, filter and sort directly rather than
using aligned KVP parameter lists. Maintaining a separate executor would risk different paging,
authorization and output semantics.

## Decision

The bounded read XML parser accepts 1..32 ad-hoc `Query` children, including self-closing queries,
for WFS 1.0, 1.1 and 2.0.
Each query owns exactly one type expression, zero or more projection values, at most one validated
FES filter, and at most one bounded sort block. Query state is finalized and cleared at its closing
element, preventing values from leaking into the next query. StoredQuery and ad-hoc Query forms stay
mutually exclusive, joins remain rejected by the common planner, and entity/doctype/depth/body/text
limits remain unchanged.

After parsing, type names are serialized into the internal parenthesized KVP context. Query-local
projection, filter and sort values use one repeated internal parameter per query, including an empty
value when absent. This preserves arbitrary validated XML text such as a literal containing `)(`
without treating it as a group boundary. The ADR 0256 planner,
conjunctive authorization boundary, global paging, aggregate hits and `GeoJSON`/GML streaming paths
then execute both HTTP encodings identically.

## Consequences

Parser regressions cover query-local projection, filter and sort, missing values, global paging and
self-closing queries, including a filter literal containing the former delimiter sequence. The
authenticated routed-store HTTP vertical now verifies both nested KVP and multi-query XML POST
return the same second-type row under one aggregate page. ADR 0259 extends the executor with the
version-specific WFS 1.0 GML2 and WFS 1.1 GML3.1 collection envelopes. Joins and live
reference/PostGIS differential evidence remain pending. ADR 0258 records reference-compatible CSV.

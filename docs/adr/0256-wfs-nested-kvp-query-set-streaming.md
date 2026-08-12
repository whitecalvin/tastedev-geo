# ADR 0256: WFS nested KVP query sets stream under one request page

## Context

GeoServer parses WFS 2.0 `TYPENAMES=(a)(b)` as two ordered query objects. Its request reader applies
one query-level value to every query, aligns multiple values by position, fills missing trailing
values with null, and rejects more values than queries. The Rust planner previously accepted one
type only. ADR 0255 closed the authorization gap that would otherwise have checked only the first
type.

The current core datastore API supports independent typed queries but not joins. GeoServer's CSV
encoder writes only the first feature collection; ADR 0258 preserves that observable behavior.

## Decision

WFS 2.0 KVP accepts at most 32 parenthesized type groups, each containing exactly one safe type.
Multiple names inside one group are joins and fail closed. `PROPERTYNAME`, XML `FILTER` and `SORTBY`
parenthesized groups align by query; a single value is replicated and missing trailing values are
unconstrained. `CQL_FILTER` uses GeoServer's semicolon list semantics while preserving semicolons
inside quoted literals. Malformed delimiters, excess values, legacy grouping, identifiers/stored
queries mixed with groups, and unsafe names fail before datastore access.

The query-set plan owns `STARTINDEX` and `COUNT`. Execution counts each bounded query, applies offset
and count once across the ordered aggregate, and prepares only the required per-query streams.
`GeoJSON` and WFS 2.0 GML emit one feature per bounded chunk without retaining rows. GML declares all
validated non-reserved prefix/URI pairs and reports aggregate counts. No explicit count is capped by
the request's `max_features`, and aggregate preflight cannot exceed `max_scan_features`. Hits sums
the same bounded queries and preserves grouped types in its continuation URL. Multi-query CSV
executes and serializes only the first query collection as described by ADR 0258.

## Consequences

Unit tests fix grouping, alignment, quoted CQL, join/malformed/33-group rejection, query order,
request-wide paging, multi-namespace GML, aggregate counts and the default feature ceiling. An
authenticated HTTP test routes two public types through independent stores, requires both grants,
returns the second type after a global offset, and verifies aggregate hits. ADR 0257 connects
multi-query XML POST to the same executor. Joins and live reference/PostGIS differential evidence
remain pending.

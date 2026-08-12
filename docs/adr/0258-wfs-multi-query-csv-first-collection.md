# ADR 0258: WFS multi-query CSV preserves first-collection encoding

## Context

The reference CSV output format obtains index zero from the feature-collection response and never
iterates later collections. The service still applies request-wide paging while building those
collections. Consequently CSV exposes rows from only the first query, and an offset at or beyond
that query's matched rows produces the first schema's header with no rows.

## Decision

For a multi-query CSV plan, execute only the first bounded query with the request-wide offset and
count. Reuse the existing single-query streaming CSV encoder and cumulative output ceiling. Do not
merge schemas, append later query rows, or silently switch formats. GeoJSON and GML retain their
aggregate behavior.

XML query-local values are carried as repeated internal parameters rather than delimiter-framed
text. This prevents validated XML filter literals containing `)(` from changing query boundaries.
The public KVP parenthesized syntax and its bounded parser remain unchanged.

## Consequences

Unit coverage verifies two first-query CSV rows, no second-query row, and header-only output when
the global offset reaches the end of the first collection. An authenticated routed-store HTTP test
verifies `text/csv` and first-collection selection. Live reference capture remains unavailable, so
the source-derived behavior is verified code-only and WFS-003 remains partial. ADR 0259 covers
legacy multi-query XML/GML envelopes.

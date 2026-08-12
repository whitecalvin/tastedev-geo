# ADR 0251: WFS 1.0 and 1.1 FEATUREID share the bounded identifier contract

## Context

GeoServer treats FEATUREID as the WFS 1.0/1.1 predecessor of WFS 2.0 RESOURCEID. After ADR 0250,
the modern parameter supported bounded same-type lists and type inference while legacy requests
still required TYPENAME and could not express the equivalent selection.

## Decision

The common identifier parser selects RESOURCEID only for WFS 2.0 and FEATUREID only for WFS 1.0 or
1.1. Supplying the wrong versioned spelling, both spellings, or another filter fails closed. Legacy
FEATUREID receives the same 256-identifier list bound, 1,024-byte item bound, safe character set,
same-type check, inferred type, explicit-type consistency and ResourceId/OR lowering as RESOURCEID.

The HTTP selection preflight recognizes FEATUREID without TYPENAME. Authorization derives the layer
from the first qualified FEATUREID when no explicit type is present, while the semantic planner
validates the complete list before datastore execution.

## Consequences

WFS 1.0 and 1.1 unit tests prove same-type inference and bounded OR construction. Cross-version
parameter use, mixed types and competing filters are rejected. HTTP tests bind the legacy inferred
layer and prove FEATUREID returns exactly one requested GeoJSON row. Multi-type KVP grouping and live
reference differential evidence remain pending.

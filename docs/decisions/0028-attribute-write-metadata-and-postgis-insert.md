# ADR 0028: Attribute write metadata and PostGIS Insert

## Status

Accepted for direct PostGIS stores. Production routed writes remain disabled.

## Decision

- Every datastore attribute has an explicit write mode: `Required`, `Defaulted`, or `GeneratedAlways`. Deserialization defaults older schema documents to `Required` so absent metadata never silently relaxes validation.
- Read validation still requires every non-nullable value in returned features. Insert validation is separate: it permits omitted defaulted/generated attributes, rejects missing required non-nullable attributes, and rejects explicit values for generated-always attributes.
- PostGIS discovery derives the mode from `information_schema.columns` default, identity generation, and generated-column metadata. Identity `ALWAYS` and stored generated columns are `GeneratedAlways`; serial/default and identity `BY DEFAULT` columns are `Defaulted`.
- Insert statements contain only catalog-validated, quoted column names. Every supplied value is bound through the same typed scalar, temporal, binary, geometry, CRS, and geography boundary as Update. Missing values are omitted so PostgreSQL applies its declared behavior.
- Each statement uses `RETURNING <primary-key>::text`; WFS transaction summaries therefore contain the native database identifier rather than the parser's temporary client-side identifier.
- Direct `PostgisStore` advertises Insert after unit and live temporary-table rollback evidence. `RoutedVectorStore` continues to strip every write capability, so this decision does not activate public production WFS-T.

## Consequences

Generated keys and defaulted columns no longer require clients to fabricate values, while generated columns cannot be overridden. Multi-feature inserts remain sequential within one dedicated transaction and are atomically rolled back by the WFS executor on any failure. Future work must add batch optimization without weakening per-feature returned-ID ordering, production writer routing and authorization, durable locks, TLS, and reference-server differential evidence.

# ADR 0021: WFS resource identity

## Status

Accepted for the read-only core profile.

## Decision

- FES `ResourceId` is represented as feature identity in the shared filter AST and datastore predicate contract; it is never rewritten as a user-visible attribute comparison.
- A Filter may contain one ResourceId or multiple ResourceId children with OR semantics. Mixed unwrapped predicates, unknown attributes, text content, unsafe characters, empty values and values over 512 bytes fail closed.
- WFS removes an exact advertised type-name prefix before datastore execution and prefixes raw store identifiers when producing GeoJSON, CSV and GML. Already-prefixed identifiers are not prefixed twice.
- PostGIS compares the configured primary-key column as text using a bind parameter. GeoPackage compares a bound integer `rowid`; Shapefile uses the common in-memory feature-identity evaluator.
- Backend SQL identifiers continue to come only from validated catalog/schema metadata, while every request-supplied resource identifier is a runtime parameter.

## Consequences

Resource identity remains distinct from schema properties and is portable across the implemented stores. Returned WFS identifiers can be submitted as ResourceId values without exposing backend key-column names. Compound backend keys, non-integer GeoPackage identifiers, FES 1.x `FeatureId`, cross-type ResourceId filters and live reference differential evidence remain follow-up work.

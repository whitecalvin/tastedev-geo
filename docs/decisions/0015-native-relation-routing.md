# ADR 0015: Native relation metadata and public type routing

## Status

Accepted for the read-only core profile.

## Decision

- A catalog store may retain an optional native schema and each vector resource may retain an optional native type name. These fields contain identifiers only; connection hosts, database names, users, passwords and arbitrary connection parameters are not part of the catalog model.
- The GeoServer data directory importer reads the PostGIS `schema` connection entry through an exact allowlist and reads `nativeName` from feature type metadata. Both use the same conservative identifier grammar as the PostGIS adapter. Invalid values produce deterministic import issues instead of being normalized or guessed.
- PostGIS production assembly requires both identifiers. It discovers exactly one primary-key column for the named relation using bound system-catalog query parameters, constructs the relation through the SQL identifier validator, and then performs normal schema discovery.
- Composite or missing primary keys, missing metadata, unavailable relations and invalid routes prevent the complete logical store from being activated. A partially assembled multi-resource store is never published.
- Public WFS/WMS type names remain independent of native relation names. `RoutedVectorStore` performs the alias translation and advertises only capabilities common to every route; write capabilities remain disabled until a cross-route transaction coordinator is verified.
- `connect_first_compatible` remains a diagnostic/integration helper and is not used by production catalog assembly.

## Consequences

Multi-resource PostGIS stores can be assembled deterministically without selecting whichever spatial table happens to sort first. Existing serialized catalogs remain readable because the new fields default to absent, but database stores without explicit native metadata fail closed and must be re-imported or migrated. Relations with composite keys remain a documented compatibility gap rather than receiving unstable feature identifiers.

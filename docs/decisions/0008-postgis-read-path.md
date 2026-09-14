# ADR 0008: Read-only PostGIS adapter and parameterized pushdown

- Status: accepted
- Date: 2026-08-07

## Context

The first datastore vertical slice must discover spatial schemas, push supported queries into PostgreSQL safely, stream rows without buffering the complete result, and cancel backend work. Identifiers cannot be bind parameters, while all runtime values must be.

## Decision

- Catalog relation descriptors accept only portable PostgreSQL identifiers and quote every schema, table, ID, projection, filter, geometry, and sort identifier.
- Runtime comparison values, BBOX ordinates/SRID, limit, and offset are bind parameters. Values are never interpolated into SQL.
- Common literal types are made deterministic with safe column casts: int32 comparisons use int8, floating comparisons use float8, and string/date/time/UUID-compatible comparisons use text.
- Schema discovery uses `information_schema.columns` and PostGIS geometry metadata. Unsupported column types make the relation explicitly unsupported instead of being silently coerced.
- Geometry columns are selected as EWKB and decoded by the bounded geometry codec. Other projected values are decoded according to the discovered schema.
- Feature delivery uses the PostgreSQL row stream directly. Request cancellation and feature-limit termination issue a database cancel request and emit one stable terminal error.
- The adapter advertises only read capabilities. Transactions and writes remain disabled until the backend transaction conformance suite is implemented.
- Backend and connection failures collapse to stable errors that contain no SQL, server messages, connection strings, or credentials.

## Consequences

- SQL injection through property names and values is blocked at separate identifier and parameter boundaries.
- Relations containing unsupported types are not partially exposed in the initial profile.
- The initial connector is `NoTls`; a production TLS connector and certificate policy are mandatory before release.
- Diagnostic auto-discovery is for conformance only. Production catalogs use explicit relation descriptors.

## Verification

- `cargo clippy -p tastegeo-datastore-api -p tastegeo-store-postgis --all-targets --all-features -- -D warnings`
- `cargo test -p tastegeo-datastore-api -p tastegeo-store-postgis`
- `cargo test -p tastegeo-store-postgis tests::integration_discovers_and_streams_postgis_without_writes -- --ignored --exact`

The external integration test loads `POSTGIS_URL` without printing it and performs only reads. It verifies schema discovery, typed streaming, ID sorting, paging, parameterized equality, BBOX execution, and cancellation against the configured PostGIS instance without creating or changing data.

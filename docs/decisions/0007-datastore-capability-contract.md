# ADR 0007: Capability-negotiated datastore contract

- Status: accepted
- Date: 2026-08-07

## Context

PostGIS and file-backed stores differ in projection, filtering, sorting, paging, cancellation, and write support. Service crates must not assume behavior a backend cannot provide, and large result sets must remain bounded and cancellable.

## Decision

- Vector stores expose object-safe asynchronous schema discovery, query, and transaction interfaces.
- Schemas define typed, nullable attributes plus an optional geometry attribute and CRS. Features and queries are validated against the schema before backend execution.
- Queries model projection, normalized predicates, BBOX, sorting, offset, and limit. Each query computes its required capabilities, and missing behavior is returned as an explicit unsupported-capability error.
- Result delivery is a feature stream. A common wrapper enforces request cancellation and a maximum feature count, emits one terminal error, and then terminates.
- Raster stores expose bounded window streams and opaque feature-info responses. A batch feature-info call defaults to exactly one query; routed stores permit multiple public coverages only when every route resolves to the same backend instance, then rewrite all names before one backend call. Cross-backend response aggregation is rejected because opaque text, JSON, GML, and vendor profiles cannot be merged without changing semantics.
- Transactions are explicit read-only or read-write objects. Insert, update, delete, query, commit, and rollback share the request cancellation context. Finalization consumes the transaction so commit or rollback cannot be invoked twice.
- Backend errors exposed through the common boundary are stable categories and do not contain SQL, credentials, file paths, or connection strings.

## Consequences

- Service logic can negotiate or reject unsupported operations before executing backend work.
- Stores may support additional internal pushdown, but cannot advertise a capability without satisfying the common contract tests.
- Backend adapters remain responsible for native query cancellation and true transactional atomicity; the common bounded stream provides a second cancellation and output-limit boundary.

## Verification

- `cargo clippy -p tastegeo-datastore-api --all-targets --all-features -- -D warnings`
- `cargo test -p tastegeo-datastore-api`

Tests cover schema and feature validation, query property validation, capability negotiation, bounded streaming, cancellation, same-backend raster batch routing, cross-backend rejection, read-only write rejection, staged transaction visibility, rollback isolation, and atomic commit publication.

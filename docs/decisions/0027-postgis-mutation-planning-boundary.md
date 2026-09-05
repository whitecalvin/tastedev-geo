# ADR 0027: PostGIS mutation planning boundary

## Status

Accepted. Direct PostGIS stores activate bounded Update/Delete transactions; production routing and Insert remain disabled.

## Decision

- Update and Delete use catalog-validated relation/property identifiers and bind every runtime value. String, numeric, temporal, binary, geometry, SRID, and predicate values never become SQL text.
- Mutation queries must have one typed predicate and cannot contain projection, BBOX, sorting, paging, or offset semantics. This prevents an apparently bounded request from becoming an unbounded write.
- Primary-key updates are rejected. Empty updates and schema/type/CRS mismatches fail before a backend call.
- Geometry values are encoded as bounded WKB and reconstructed with a separately bound SRID. Geography writes require EPSG:4326 in the initial profile.
- A direct `PostgisStore` advertises `Transactions`, `Update`, and `Delete` only because every transaction owns a dedicated connection from `BEGIN` through explicit `COMMIT` or `ROLLBACK`. Cancellation is checked before begin and mutation execution, and a live database test proves empty commit, read-only rejection, update followed by rollback, and unchanged external reread.
- PostgreSQL serialization failures and deadlocks are mapped by SQLSTATE to a stable, non-disclosing `TransactionConflict`; constraint and transport failures remain `TransactionFailed`. Backend diagnostic text is never copied into the public datastore error. A live two-connection advisory-lock cycle verifies the deadlock mapping, and a cancellable long-running statement verifies mid-execution cancellation and rollback recovery.
- Production `RoutedVectorStore` assembly continues to remove all write capabilities. Public WFS-T advertisement therefore remains disabled until authorization, single-writer routing, durable locking, and failure recovery are proven together.
- Insert activation and generated/default/identity metadata are specified by ADR 0028.

## Consequences

SQL injection and accidental unfiltered mutation risks are testable independently of database availability. A dropped dedicated connection lets PostgreSQL roll back an unfinished transaction, while explicit success and failure paths issue commit or rollback. Remaining release work includes TLS transport, live serialization-failure coverage, pool/restart recovery, durable locks, and production WFS-T routing/advertisement.

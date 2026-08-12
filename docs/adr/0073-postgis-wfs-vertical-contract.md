# ADR 0073: PostGIS-to-WFS vertical integration contract

## Status

Accepted.

## Decision

- PostGIS WFS integration evidence uses a connection-local temporary spatial table inside an
  explicit transaction. The test rolls the transaction back and persists no catalog or database
  state.
- The same discovered `FeatureType`, parameterized `VectorStore` query path, bounded
  `QueryContext`, and public WFS serializer used by the server must produce GeoJSON, GML 3.2, and
  CSV from actual database rows, including Unicode attributes and stable public feature IDs.
- Test-only cleartext transport remains explicitly selected by the integration harness. Production
  connection assembly continues to require an explicit non-downgradable `sslmode=require` or
  `sslmode=disable`; test success does not relax that policy.
- Connection strings, discovered schemas, database errors, and row contents are not logged or
  stored as fixtures by the integration test.

## Evidence and limits

- The live read-only Unicode lower/upper/length comparison passes against the connected PostGIS
  server.
- A transaction-local two-row Point table is discovered and served through the public WFS
  execution function in all three core formats; the transaction is then rolled back.
- Automatic production discovery using the current connection setting still fails closed because
  it does not declare an accepted transport mode. Consequently this evidence does not activate
  the configured reference feature types or prove candidate/reference successful body equality.
- HTTP streaming, long-running cancellation, TLS certificate/hostname verification, connection
  pooling, database restart recovery, and successful same-dataset reference differential remain
  release gaps.

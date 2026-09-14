# ADR 0009: Bounded filter parsing and typed datastore lowering

- Status: accepted
- Date: 2026-08-07

## Context

CQL/ECQL and OGC Filter are untrusted request languages. They require deterministic resource limits, schema-aware type checking, and a backend-independent representation before any datastore pushdown. Unsupported operators must not broaden a query by being ignored.

## Decision

- CQL tokenization and parsing enforce input-byte, token, AST-node, nesting-depth, literal-byte, and `IN` cardinality limits.
- The initial core profile supports boolean composition, comparisons, `BETWEEN`, `LIKE`/`ILIKE`, `IS NULL`, `IN`, `BBOX`, and `INCLUDE`/`EXCLUDE`.
- OGC Filter XML uses a bounded streaming reader. DTDs, processing instructions, and general entity references are rejected, and external entities are never resolved.
- Both syntaxes lower into the same expression tree and then into typed datastore predicates validated against a discovered feature schema.
- Property names never become raw SQL. Datastore adapters validate and quote identifiers, while all literals remain runtime bind parameters.
- Unsupported functions, arithmetic, resource identifiers, and spatial predicates other than `BBOX` return an explicit unsupported error. They are not ignored or evaluated approximately.

## Consequences

- Parsing cost and expression complexity are bounded before datastore work begins.
- The supported subset has one type-checking and pushdown path across CQL and XML.
- Full FES function/arithmetic and spatial predicate coverage remains a documented compatibility gap for later service work.

## Verification

- `cargo clippy -p tastegeo-filter -p tastegeo-datastore-api -p tastegeo-store-postgis --all-targets --all-features -- -D warnings`
- `cargo test -p tastegeo-filter -p tastegeo-datastore-api -p tastegeo-store-postgis`
- PostGIS integration test with `POSTGIS_URL` loaded only into the test process and never printed
- Workspace format, clippy, test, and Phase 0 regression gates

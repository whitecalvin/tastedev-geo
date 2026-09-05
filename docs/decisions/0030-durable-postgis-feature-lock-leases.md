# ADR 0030: Durable PostGIS feature-lock leases

## Status

Accepted for an opt-in backend and operator-controlled schema. Production advertisement remains pending.

## Decision

- `lock-postgis` implements the asynchronous `FeatureLockBackend` contract with token and feature lease tables, database-clock expiry, owner-bound refresh/release, bounded capacity, and serializable acquisition guarded by a table-namespace advisory transaction lock.
- `ALL` rolls back the whole acquisition when any requested feature conflicts or capacity is insufficient. `SOME` commits only the available bounded subset and reports every omitted identifier. Expired token cleanup cascades to its feature rows.
- Schema and table-prefix identifiers are validated before quoting. Every owner, token, type name, feature identifier, and duration is a bound parameter. Backend diagnostics and connection values never cross the public error boundary.
- The backend never creates or changes persistent schema. `LockTableNames::migration_sql` provides idempotent DDL for an operator-controlled migration, while startup verifies exact columns, types, nullability, primary keys, and the token foreign key with delete cascade.
- Server selection is opt-in and fail-closed. Both `GEOSERVER_RS_LOCK_SCHEMA` and `GEOSERVER_RS_LOCK_PREFIX`, plus the existing `POSTGIS_URL`, are required to select the durable backend. Missing configuration keeps the process-local default; partial, invalid, unreachable, or incompatible configuration fails startup. Atomic data-directory reload reuses the selected backend instance.

## Consequences

A connection-local temporary-table integration test proves schema verification, cross-type atomic acquisition, `ALL`/`SOME`, owner isolation, refresh, release, expiry, and takeover without persistent database changes. Shared persistent-table multi-process contention, process restart recovery, database restart, TLS, operational migration/rollback rehearsal, WFS capability advertisement, and reference differential evidence remain release gates. Until those pass, production WFS-T and LockFeature stay unadvertised and WFS-004 remains partial.

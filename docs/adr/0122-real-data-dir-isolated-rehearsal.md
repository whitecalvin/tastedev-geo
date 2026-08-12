# ADR 0122: Real data directory rehearsals are isolated and content-free

## Context

Synthetic migration tests do not prove that the configured GeoServer data directory can be walked,
copied, imported, and rolled back under its real filesystem shape. The source directory must never
be modified and its paths, contents, hashes, or secrets must not enter logs or evidence.

## Decision

Provide one explicit environment-backed rehearsal entry point. It runs four ignored integration
tests by exact name: deterministic read-only analysis, migration into a temporary directory followed
by rollback and source re-analysis, deterministic catalog import from another temporary migrated
copy followed by rollback, and a configured-backend server vertical. The server vertical parses the
active raster styles, renders a bounded Web Mercator PNG, and returns non-empty XML Capabilities for
WMS, WFS, WMTS, and WCS. The tests assert source analysis equality before and after and replace
database connection material with the `POSTGIS_URL` secret reference.

The runner imports only `GEOSERVER_DATA_DIR` and `POSTGIS_URL` into the child process; unrelated
`.env` values are not inherited. It emits only test cardinality and a pass marker. Temporary
directories are owned by the test process and removed by rollback or temporary-directory cleanup.

## Consequences

The configured data directory has reproducible non-destructive rehearsal evidence in this
environment. This does not prove deployment storage backup retention, access control, disaster
restore on a separate host, database backup, or application-image rollback, so the release-level
migration/backup/restore gate remains on hold.

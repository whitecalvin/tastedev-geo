# Durable state backup and recovery runbook

## Safety boundary

The source GeoServer data directory remains read-only. `GEOSERVER_RS_STATE_PATH` must point to a file in a separate operator-managed directory. Do not print the variable value, copy state content into tickets, or place it in a public artifact: the document contains secret-reference names and deployment topology even though it contains no literal credential values.

Only one writer process may own a state path. Multi-process writer coordination is not implemented; replicas must use distinct state paths or a single designated writer with read-only traffic replicas.

## Validate before backup

Run the diagnostics binary with the same environment and filesystem mounts as the service:

```text
cargo run --locked --bin catalog-diagnostics
```

When durable mode is configured, the JSON report includes only `present`, `used_backup`, and aggregate catalog counts. It never reports the path or document content. A non-zero exit means the primary and any last-known-good backup could not be safely validated; do not replace a known backup with that state.

## Backup

Stop REST writes or drain the instance before taking an external backup. Copy the primary and its sibling `.bak` file as opaque files into access-controlled backup storage, preserving metadata and recording an external checksum. Use platform or orchestrator facilities that do not echo file content or configured paths into shared logs.

The application itself updates `.bak` only from a fully parsed and validated primary, then atomically replaces the primary. The sibling backup is one generation behind the primary after the second successful write.

## Restore rehearsal

1. Create an isolated directory outside the source data directory and restore the opaque files there.
2. Point a non-production instance at the restored primary through its secret/configuration facility.
3. Run `catalog-diagnostics` and require `present=true`. `used_backup=true` is acceptable only for an intentional primary-corruption rehearsal.
4. Start the candidate. Readiness must become healthy only after catalog validation, backend capability discovery, full OWS graph build, and service-settings activation succeed.
5. Compare read-only WMS/WFS/WMTS/WCS requests against the pre-backup capture. Do not route writes during this check.
6. For a corruption rehearsal, damage only an isolated copy of the primary. Verify startup uses the validated sibling backup, rebuilds the complete graph, and atomically repairs the isolated primary. Then damage both isolated files and verify startup fails closed.

## Rollback

Drain writes and restore the previously verified opaque primary/backup pair. An image rollback does not roll back PostGIS transactions, durable feature-lock tables, or other external state; those require their own approved database migration and recovery procedure. Record checksums and test outcomes without recording paths, URLs, credentials, or document contents.

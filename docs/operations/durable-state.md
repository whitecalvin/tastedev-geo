# Durable state backup and recovery

## Boundary

`GEOSERVER_RS_STATE_PATH` is an absolute file outside `GEOSERVER_DATA_DIR`. The data directory is
read-only source configuration; durable REST state is single-writer candidate-owned state. The
primary and its `.bak` sibling are opaque documents and must be copied together without editing.
Database backup and rollback are separate operator procedures.

## Backup

1. Stop administrative writes or drain the candidate instance.
2. Run `catalog-diagnostics` against the configured state path. Continue only when it reports a
   valid primary or validated backup without revealing paths or contents.
3. Copy primary and backup to access-controlled storage and record independent checksums.
4. Resume traffic only after the copy and checksum verification complete.

## Isolated restore rehearsal

1. Restore both files into a new directory owned by the runtime UID and not beneath the source
   data directory.
2. Start an isolated candidate with the restored absolute state path, read-only source data, and
   no administrative traffic.
3. Require readiness, catalog diagnostics, and representative WMS/WFS/WMTS/WCS safe reads to
   succeed before promotion.
4. Corrupt a copy of the primary and verify validated last-known-good recovery. Corrupt both copies
   and verify fail-closed startup.

Rollback restores the previous immutable application image and the matched primary/backup pair.
It never rewrites the original GeoServer data directory and never implicitly rolls back PostGIS.

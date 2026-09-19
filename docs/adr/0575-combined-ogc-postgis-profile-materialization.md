# ADR 0575: Materialize WFS 1.0 CITE relations into the combined OGC database

## Status

Accepted locally after the Attempt 43 capability-inventory diagnosis.

## Context

The combined data directory contains the fixed `cdf` and `cgf` publications, but the isolated
PostGIS fixture previously initialized only the WFS 2.0 `sf` dataset. TasteGeo intentionally ignores
literal datastore credentials from GeoServer XML and binds all imported PostGIS stores to the
operator-provided `POSTGIS_URL`. The unavailable `cdf/cgf` relations were therefore removed from the
active catalog and WMS advertised only the seven remaining layers.

## Decision

- Pin the authoritative GeoServer WFS 1.0 SQL by SHA-256 before using it.
- Materialize an LF-normalized attempt-local copy that changes only its database connection
  directive from `cite_wfs10` to the combined `cite_wfs20` database.
- Require the exact fourteen-table WFS 1.0 inventory and reject source drift, additional connection
  directives, linked inputs, non-attempt destinations and overwrites.
- Mount the materialized SQL read-only as the final initialization input, then verify all fourteen
  relations from the initialized database before admitting an OGC candidate.
- Record the source and materialized digests without recording an absolute source path or any
  credential.

This fixes the fixture/backend binding. It does not weaken the fixed 88-test WMS contract and does
not authorize another official suite execution.

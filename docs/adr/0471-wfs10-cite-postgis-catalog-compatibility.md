# ADR 0471: WFS 1.0 CITE PostGIS catalog compatibility

## Status

Accepted after the first complete candidate-set checkpoint failed at WFS 1.0.

## Context

The exact candidate-set attempt passed WMS 1.1 and WMS 1.3, then preserved a non-resumable WFS 1.0
failure checkpoint with 14 pass, 130 direct failures and 5 inherited failures. The candidate advertised
zero of the ten fixture types even though the isolated GeoServer advertised all ten.

The authoritative data directory uses the legacy GeoServer `dbtype=postgisng` connection entry without
a top-level store `type` or explicit schema entry. Its Compose initialization creates a dedicated
fixture database rather than placing the CITE relations in the image default database. Several fixture
relations also contain both `boundedBy` and the test geometry property as registered PostGIS geometry
columns.

## Decision

- Recognize only the allowlisted `dbtype` entry when a datastore has no top-level `type`; never import
  database, user or password entries into the catalog.
- Apply GeoServer's PostGIS default `public` schema when the schema entry is absent, while retaining the
  existing strict identifier validation.
- Discover every registered geometry/geography column in a named relation. Preserve all of them as
  typed attributes, select a non-`boundedBy` column as the primary geometry, and reject duplicate or
  mixed-CRS metadata.
- Bind the task-local candidate connection to the fixture database declared consistently by both CITE
  datastores and require an explicit loopback transport policy. Preserve prior task env files rather
  than overwriting them.

## Verification

The new ignored catalog integration imports exactly two stores and all ten required public resources.
The server integration connects to the isolated fixture and activates all ten resources with no store
issue. The read-only PostGIS connection test, focused Clippy, workspace all-target/all-feature Clippy
with warnings denied, workspace unit/doc tests and formatting all pass. A release diagnostic candidate
advertises 10/10 fixture types and returns success for representative DescribeFeatureType and
GetFeature requests. The failed candidate-set checkpoint remains non-resumable and release-ineligible.

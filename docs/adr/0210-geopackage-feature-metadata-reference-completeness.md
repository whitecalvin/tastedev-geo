# ADR 0210: GeoPackage feature metadata reference completeness

## Status

Accepted as partial core-profile compatibility.

## Context

Feature discovery used an inner join between `gpkg_contents` and
`gpkg_geometry_columns`. If a container also had a `features` contents row without
geometry metadata, or an orphan geometry metadata row without a matching feature
contents row, that invalid entry disappeared from the join. One unrelated valid table
was enough for activation to succeed with a silently partial catalog.

## Decision

- Before joined discovery, reject any lowercase `features` contents row with no
  geometry metadata row.
- Reject any geometry metadata row without a matching lowercase `features` contents
  row.
- Retain duplicate joined metadata rejection, the 256-feature catalog ceiling, and all
  per-table schema checks as independent boundaries.
- Return activation-time invalid schema rather than exposing a partial catalog.

## Consequences

The published feature catalog is referentially complete in both metadata directions.
Tests add a missing-geometry feature table and an orphan geometry row alongside an
otherwise valid fixture, proving neither can be hidden by the inner join. Core-table
DDL constraint equivalence, feature views, extension metadata, and deployment-owned
containers remain partial compatibility.

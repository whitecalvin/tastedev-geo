# ADR 0274: GeoPackage local SRS authority alias

## Status

Accepted for the read-only core profile.

## Context

GeoPackage geometry headers and metadata use the package-local `srs_id`, while
`organization_coordsys_id` identifies the coordinate reference system within its authority. The
adapter incorrectly required those two identifiers to have the same numeric value and used the
local identifier as the public EPSG code. A valid package-local alias was therefore rejected or
could not be represented without mislabelling coordinates.

## Decision

- Continue requiring `gpkg_contents.srs_id` and `gpkg_geometry_columns.srs_id` to match exactly.
- Preserve that positive, bounded local identifier in geometry metadata and compare every streamed
  GeoPackage binary header against it.
- Resolve the public CRS independently from the referenced SRS row. The core profile accepts only
  the EPSG authority and maps its positive `organization_coordsys_id` to `CrsId::Epsg`.
- Do not infer a CRS from `srs_id`, WKT text, names, or SQLite affinity. Non-EPSG authorities,
  undefined SRS rows and invalid authority codes remain fail-closed.
- This mapping does not claim a general custom-WKT transformation engine. Existing CRS capability
  checks still decide whether a requested reprojection is executable.

## Verification

A standards-shaped package uses local SRS ID 100000 for contents, geometry metadata and every
geometry header while declaring EPSG authority code 4326. Activation publishes `EPSG:4326`, a
ResourceId geometry query decodes successfully, and the independent header-ID check remains active.
The focused regression and all 62 GeoPackage tests pass with one deployment fixture ignored;
all-target/all-feature Clippy passes with warnings denied and formatting is clean.

## Consequences

Valid authority aliases no longer require rewriting a read-only package, and public OGC CRS labels
no longer depend on an unrelated local integer. Custom/undefined CRS transformation, semantic WKT
equivalence, deployment fixtures and live reference differential remain separate HOLD evidence.

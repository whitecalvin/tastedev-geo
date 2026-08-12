# ADR 0202: GeoPackage SRS reference integrity

## Status

Accepted as partial core-profile compatibility.

## Context

The adapter previously labeled every non-negative geometry SRS identifier as EPSG
using only `gpkg_geometry_columns.srs_id`. It did not verify the corresponding
`gpkg_contents` value or the referenced `gpkg_spatial_ref_sys` authority record.

## Decision

- Read both contents and geometry-column SRS identifiers and require exact equality.
- Require a referenced `gpkg_spatial_ref_sys` row before publishing the feature schema.
- For the current core profile, require authority `EPSG` case-insensitively and require
  `organization_coordsys_id` to equal the GeoPackage SRS identifier.
- Reject negative, missing, mismatched, or non-EPSG metadata with `InvalidSchema`.
- Keep row binary-header SRS validation as an additional independent integrity check.

## Consequences

The store can no longer advertise an invented EPSG CRS from contradictory container
metadata. Tests cover contents/geometry mismatch, non-EPSG authority, missing reference,
standards-shaped local and cross-store fixtures, and catalog-to-WFS publication.
Undefined/custom SRS and deployment-owned container compatibility remain outside the
verified core profile.

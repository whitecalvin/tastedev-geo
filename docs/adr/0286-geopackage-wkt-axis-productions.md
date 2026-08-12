# ADR 0286: GeoPackage WKT axis productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

OGC 12-063r5 defines `AXIS` with a quoted name and one of 39 bare direction values, followed in
order by a direction-specific supplement, optional `ORDER`, optional unit and identifiers. The
built-in EPSG profile checked only root axes needed by four known CRS definitions, so other and
nested axes could retain unknown directions, misplaced elements or malformed `MERIDIAN` and
`BEARING` values.

## Decision

- Scan and validate at most 256 `AXIS` elements across the complete parsed WKT document.
- Require a non-empty quoted axis name and a bare, case-insensitive member of the 39-direction OGC
  domain.
- Allow optional `MERIDIAN[longitude, angle-unit]` only after north or south, with a finite longitude
  and a valid `ANGLEUNIT` or legacy `UNIT` production.
- Require exactly one finite-value `BEARING` immediately after clockwise or counterClockwise and
  reject bearing on every other direction.
- Permit at most one `ORDER`, then at most one common unit, then at most 16 strict WKT2 `ID`
  elements. Reject duplicate, reordered, legacy `AUTHORITY` or unrelated suffixes.

## Verification

Focused tests cover every standard direction, north/south meridians, clockwise bearings, complete
ordered suffixes, malformed names/directions/supplements, duplicate or reordered suffixes, 17 IDs
and a 257-axis ceiling. The GeoPackage suite passes 71 tests with one deployment fixture ignored;
the GeoPackage/Shapefile semantic comparison, catalog-routed server bootstrap, related
warnings-denied Clippy and formatting pass.

## Consequences

Every AXIS, direction-specific MERIDIAN/BEARING and axis suffix sequence now has a bounded common
production before publication. WKT2:2019 `southSouthWest` is added by ADR 0294. Ellipsoid productions are handled by ADR 0287. Remaining non-axis
keyword productions, custom or undefined transformations and live reference differential remain
HOLD work.

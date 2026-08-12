# ADR 0275: GeoPackage WKT authority consistency

## Status

Accepted for the read-only core feature profile.

## Context

GeoPackage uses the selected WKT definition to define a spatial reference system. The local
`srs_id` is not guaranteed to equal an authority code. After separating those identifiers, the
adapter could still publish an EPSG CRS when a structurally valid selected WKT carried a conflicting
top-level authority identifier.

OGC GeoPackage 1.4 Requirements 11 and 12 define the required and referenced SRS rows, and the CRS
WKT extension gives `definition_12_063` priority over the legacy `definition`. OGC 12-063 states that
reading software should raise an exception or warning when a WKT value conflicts with an authority
identifier.

## Decision

- For every published core feature SRS, select `definition_12_063` when the validated extension
  column is present and non-`undefined`; otherwise select the legacy `definition`.
- Require the selected definition to pass the existing 64 KiB, 64-depth structural WKT boundary.
- Inspect at most 16 direct child `ID` or legacy `AUTHORITY` elements of the root CRS. Nested datum,
  ellipsoid, unit, method and parameter identifiers do not identify the root CRS.
- If the root carries identifiers, require at least one EPSG identifier matching
  `organization_coordsys_id`, and reject malformed or conflicting EPSG identifiers. Other root
  identifiers may coexist with a matching EPSG identifier.
- Continue accepting a structurally valid root CRS with no identifier because identifiers are
  optional in the WKT grammar. Do not infer semantic equivalence from the CRS name.
- For the built-in transformation profiles, require the root family to match the authoritative EPSG
  classification: EPSG:4326 is geographic, while EPSG:3857, 5179 and 5186 are projected. Do not
  invent a classification for other EPSG codes.
- Apply the coordinate-system axis and unit decision in ADR 0276 to those built-in profiles. This
  supersedes the earlier root-unit-only interpretation: modern WKT may place the correct unit on
  every direct axis instead of using one coordinate-system unit.

## Verification

Focused tests prove that a nested EPSG datum ID is ignored for root identity, a matching root EPSG
ID passes, mismatching EPSG and non-EPSG-only root IDs fail, and an identifier-free valid WKT passes.
The CRS WKT extension mutation suite rejects a structurally valid modern WKT whose root ID conflicts
with EPSG metadata. Additional cases reject a projected root labelled EPSG:4326 and a geographic root
labelled EPSG:3857, accept the projected EPSG:3857 root, and retain an unclassified private EPSG root.
Axis/unit cases are recorded in ADR 0276.
All 63 GeoPackage tests pass except the one deployment-owned fixture that remains explicitly ignored;
all-target/all-feature Clippy passes with warnings denied and formatting is clean.

## Consequences

The adapter no longer silently publishes an authority-labelled feature CRS contradicted by an
explicit root WKT identifier. Full WKT grammar and semantic equivalence, parameter/datum comparison,
datum/parameter comparison, custom or undefined transformation, deployment fixtures and live reference
differential remain separate HOLD work.

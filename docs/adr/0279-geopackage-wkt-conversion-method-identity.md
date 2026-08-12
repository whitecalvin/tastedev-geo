# ADR 0279: GeoPackage WKT conversion-method identity

## Status

Accepted for the read-only built-in projected CRS profile.

## Context

A projected WKT can match the expected CRS family, base geodetic model, coordinate system and root
identifier while naming another map projection. The built-in transformation profile uses Popular
Visualisation Pseudo Mercator (EPSG method 1024) for EPSG:3857 and Transverse Mercator (EPSG method
9807) for EPSG:5179 and 5186.

## Decision

- Modern built-in projected WKT requires exactly one direct `CONVERSION` with exactly one direct
  `METHOD`. Nested method elements cannot satisfy the contract.
- Legacy WKT1 requires exactly one direct `PROJECTION`.
- Normalize method-name spelling only by removing non-alphanumeric ASCII and folding case. Modern
  3857 accepts Popular Visualisation Pseudo Mercator; Korean grids accept Transverse Mercator.
- Legacy 3857 additionally accepts the established `Mercator_1SP` representation used by the source
  GeoServer profile. Legacy Korean grids accept `Transverse_Mercator` through the same normalization.
- If the method/projection carries identifiers, require the matching EPSG method code and reject
  conflicting or non-EPSG-only identifiers. Identifier-free method syntax remains accepted.
- Parameter presence, values, identifiers and units are intentionally a separate validation boundary.

## Verification

Focused cases accept modern identifier-free and identified methods plus the legacy 3857 spelling.
They reject missing, wrong, conflicting-ID, duplicated and nested-spoofed methods and a wrong legacy
projection. The GeoPackage suite passes 66 tests with one deployment-owned fixture ignored; the
GeoPackage/Shapefile semantic comparison and server bootstrap fixtures pass. Formatting and
all-target/all-feature Clippy for all three related crates pass with warnings denied.

## Consequences

Built-in projected CRS publication now binds the WKT to the supported projection family rather than
trusting the root CRS name or identifier alone. Full WKT grammar, custom or undefined
transformations, deployment fixtures and live reference differential remain HOLD work. Common
`METHOD`/legacy `PROJECTION` production syntax is handled by ADR 0290, and conversion parameter
equivalence by ADR 0280.

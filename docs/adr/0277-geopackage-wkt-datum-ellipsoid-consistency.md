# ADR 0277: GeoPackage WKT datum and ellipsoid consistency

## Status

Accepted for the read-only built-in CRS profile.

## Context

A root CRS identifier, family, coordinate system and axis sequence can all look valid while its base
geodetic model names another datum or ellipsoid. Publishing that definition as the metadata EPSG CRS
would make transformation behavior ambiguous or incorrect.

The EPSG definitions used by the built-in profile associate EPSG:4326 and 3857 with the WGS 84
ensemble/datum (EPSG:6326) and WGS 84 ellipsoid (EPSG:7030), whose semi-major axis is 6378137 metres
and inverse flattening is 298.257223563. EPSG:5179 and 5186 use Korean Geodetic Datum 2002
(EPSG:6737) and GRS 1980 (EPSG:7019), with semi-major axis 6378137 metres and inverse flattening
298.257222101.

## Decision

- Follow only direct structural children: geographic root or projected base geographic CRS, then
  datum/ensemble, then ellipsoid. Nested conversion or unrelated elements cannot satisfy the path.
- WGS 84 profiles accept a modern `DATUM` or `ENSEMBLE`; KGD2002 accepts `DATUM`. Legacy WKT1 uses
  direct `GEOGCS` → `DATUM` → `SPHEROID`.
- Require exactly one selected base geographic CRS, datum/ensemble and ellipsoid. Reject missing or
  duplicated components.
- If a datum/ensemble or ellipsoid carries identifiers, require a matching EPSG identifier and reject
  conflicting or non-EPSG-only identifiers. Identifier-free components remain accepted because WKT
  identifiers are optional.
- Validate finite positive semi-major axis and inverse flattening against the built-in values with a
  relative tolerance of 1e-12. This tolerates harmless decimal formatting while rejecting another
  geodetic model.
- An omitted ellipsoid length unit remains backward-compatible. If present, require a metre factor of
  1 and the version-appropriate typed or legacy unit keyword.

## Verification

Focused cases accept modern WGS 84 datum, WGS 84 ensemble, identifier-free components, legacy WKT1
and both KGD2002 projected profiles. They reject wrong datum/ellipsoid IDs, WGS 84 versus GRS 1980
flattening drift, wrong declared ellipsoid length units, missing/duplicate components and nested
spoofing. The GeoPackage suite and catalog-routed GeoPackage/Shapefile/server fixtures pass with the
deployment-owned fixture still explicitly ignored; formatting and all-target/all-feature Clippy pass
with warnings denied.

## Consequences

Built-in EPSG publication now binds the selected WKT to its geodetic model instead of trusting names.
Projected conversion method/parameter equivalence, remaining WKT productions, custom or undefined
transformations and live reference differential remain HOLD work. Common ellipsoid syntax is handled
by ADR 0287, datum and ensemble productions by ADR 0292, and explicit prime-meridian consistency by
ADR 0278.

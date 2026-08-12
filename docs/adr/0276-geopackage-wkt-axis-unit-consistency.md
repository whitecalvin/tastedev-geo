# ADR 0276: GeoPackage WKT axis and unit consistency

## Status

Accepted for the read-only built-in CRS profile.

## Context

OGC 12-063r5 requires a coordinate-system axis sequence to match its dimension. Axis order is either
implied by sequence or consistently declared with `ORDER`; two-dimensional ellipsoidal axes are
latitude/north then longitude/east. The EPSG registry defines EPSG:3857 as easting/east then
northing/north, and EPSG:5179 and 5186 as northing/north then easting/east.

The same WKT standard permits either one coordinate-system unit shared by all axes or a unit on
every axis. The previous root-unit-only check rejected the second valid representation and therefore
was not a complete implementation of the standard.

GeoPackage geometry coordinates remain stored in the standard's explicit x/y order regardless of
SRS metadata axis order. This decision validates the published CRS definition; it does not reorder
GeoPackage WKB bytes.

## Decision

- For modern built-in WKT, require exactly two direct `AXIS` elements. Legacy WKT1 may omit optional
  axes, but when it provides axes they must be a complete pair.
- Require exactly one direct modern `CS`: EPSG:4326 uses `ellipsoidal,2`, while EPSG:3857/5179/5186
  use `Cartesian,2`. Nested base-CRS coordinate systems do not satisfy this root requirement.
- Require EPSG:4326 directions north then east, EPSG:3857 east then north, and EPSG:5179/5186 north
  then east.
- Accept either no `ORDER` on both axes or `ORDER[1]` then `ORDER[2]`. Reject partial, duplicated,
  reversed or non-positive order declarations.
- Accept exactly one shared root coordinate-system unit, or no root unit and exactly one unit on
  every axis. Reject missing, partial and duplicated root/axis unit models.
- EPSG:4326 requires the degree-to-radian factor pi/180; EPSG:3857/5179/5186 require the metre factor
  1. Modern WKT requires typed `ANGLEUNIT` or `LENGTHUNIT`; legacy `UNIT` is accepted only for WKT1.
- Continue ignoring nested base-CRS axes and units when validating the projected root coordinate
  system. Other EPSG codes remain outside this built-in semantic profile.

## Verification

Focused tests cover WKT2 sequence-implied and explicit order, per-axis unit acceptance, the four
built-in EPSG axis profiles, legacy omitted axes, nested base-geographic units, and rejection of
swapped directions, partial order, partial axis units, mixed root/per-axis units, and modern legacy
unit keywords. Missing, duplicate, wrong-type and wrong-dimension modern coordinate systems are also
rejected. The complete GeoPackage suite passes except the deployment-owned fixture that remains
explicitly ignored; formatting and all-target/all-feature Clippy pass with warnings denied.

## Consequences

The adapter no longer publishes a built-in EPSG CRS whose selected WKT contradicts its authoritative
axis sequence, and it accepts both standard WKT2 unit placement forms. Full WKT grammar,
conversion-method/parameter equivalence, custom or undefined transformations,
deployment fixtures and live reference differential remain HOLD work.

# ADR 0307: GeoPackage WKT direct geodetic, geographic and projected CRS roots

## Status

Accepted for GeoPackage CRS definition activation.

## Context

After ADR 0306, the allowlisted direct geodetic, geographic and projected WKT2 roots could still be
accepted through their independently valid children without a complete root production. This left
datum, conversion, coordinate-system and metadata ordering unenforced outside the built-in EPSG
semantic profile.

## Decision

- Bound direct geodetic, geographic and projected families independently to 256 roots. Geodetic and
  geographic roots carrying a base CRS or deriving conversion remain exclusively in the derived
  validators.
- Direct geodetic/geographic roots require a quoted name, optional dynamic frame, geodetic datum or
  static ensemble, datum-only optional prime meridian, family-compatible coordinate system, exact
  axes and typed units, followed by the shared bounded metadata tail.
- Direct geodetic roots permit Cartesian/spherical 3D and read-compatible ellipsoidal 2D/3D;
  geographic roots require ellipsoidal 2D/3D north/east[/up] axes and the established angle/length
  unit composition.
- Direct projected roots require a quoted name, validated base geodetic/geographic CRS, map
  conversion, Cartesian 2D coordinate system, exactly two axes and either per-axis or one common
  length unit, followed by the shared bounded metadata tail.
- Modern child-production tests use a neutral bounded container where a complete CRS root is not the
  subject under test. Complete root tests remain independent and fail closed.

## Verification

Positive cases cover all direct aliases, dynamic/static datum forms, ensemble geographic 3D,
Cartesian and spherical geodetic systems, conversion parameters/identifiers and projected roots.
Negative cases cover incomplete or reordered roots, dynamic ensembles, wrong geographic axis/unit,
missing projected conversion, wrong projected dimension and the 257-root ceiling. The GeoPackage
suite passes 94 tests with one explicitly external fixture ignored by the generic command.

## Consequences

Every direct and derived WKT2 CRS family in the accepted allowlist now has a bounded complete root
production. Compound, bound and coordinate-operation roots, WKT1 complete-root semantics and
detailed method/parameter equivalence beyond the built-in EPSG profile remain separate work.

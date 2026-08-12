# ADR 0305: GeoPackage WKT remaining derived CRS root productions

## Status

Accepted for GeoPackage CRS definition activation.

## Context

Engineering, parametric, temporal, geodetic and geographic root keywords describe either direct or
derived CRSs. Their base and deriving-conversion children were validated independently, but a marked
derived root could still omit or reorder its coordinate system, axes, units or metadata tail.

## Decision

- Treat a root carrying its family-specific direct base CRS or `DERIVINGCONVERSION` as derived and
  require name, matching validated base, deriving conversion, family-compatible coordinate system,
  axes and the shared bounded CRS tail in order.
- Bound each derived family to 256 roots per document. Engineering roots accept the seven CS
  families and dimensions listed by WKT2:2019; ordinal systems have no unit and other spatial
  systems use all-axis units or one common unit.
- Parametric roots require `CS[parametric,1]`, one axis, optional `ORDER[1]` and exactly one
  per-axis or common `PARAMETRICUNIT`.
- Temporal roots require a one-dimensional temporalDateTime, temporalCount or temporalMeasure CS
  with a future/past axis. Date-time axes have no unit; count/measure axes require a per-axis
  `TIMEUNIT` or `TEMPORALQUANTITY`.
- Geodetic roots accept Cartesian or spherical 3D and read-compatible ellipsoidal 2D/3D; geographic
  roots require ellipsoidal 2D/3D with north/east[/up] axes. Enforce angle/length unit composition
  for ellipsoidal and Cartesian profiles and reject the projected-base-only angular unit suffix in
  a derived geodetic/geographic base.

## Verification

Positive cases cover all root aliases, dynamic/static bases, every temporal subtype, engineering
linear/Cartesian/ordinal, common and per-axis units, geodetic Cartesian/spherical and geographic
2D/3D ellipsoidal systems. Negative cases cover incomplete/reordered roots, wrong base/CS/dimension,
direction, order, unit type/source/composition, dynamic ensemble misuse and a 257-root ceiling. The
GeoPackage suite passes 90 tests with one explicitly external fixture ignored by the generic command.

## Consequences

Every WKT2 derived CRS family in the accepted root allowlist now has a bounded complete structural
production. ADR 0306 completes direct non-geodetic roots; direct geodetic/geographic/projected roots,
detailed engineering/spherical direction-to-unit semantics and conversion method/parameter
equivalence remain separate work.

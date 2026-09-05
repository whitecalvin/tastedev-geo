# ADR 0024: Explicit distance filter semantics

## Status

Accepted for the read-only core profile.

## Decision

- FES `DWithin` and `Beyond` are represented as typed distance predicates. The property, geometry, CRS, finite non-negative distance and unit remain distinct through WFS planning and datastore negotiation.
- The bounded XML parser accepts exactly one `Distance` element with exactly one `uom` or legacy `units` attribute. Unknown units, duplicate unit attributes, malformed geometry and non-finite or negative distances fail closed.
- Projected metre CRSs accept CRS/metre, kilometre and foot distances with checked conversion to native metres. Angular geometry accepts only CRS/degree distances. It does not approximate metre distances in a degree CRS.
- PostGIS lowers the predicate to parameterized `ST_DWithin`; geometry WKB, SRID and distance are separate bind parameters. Geography is restricted to EPSG:4326 and uses metre semantics. `Beyond` is the logical negation of `ST_DWithin`.
- GeoPackage and Shapefile do not claim native distance pushdown. They use the common exact Euclidean geometry evaluator after bounded feature decoding. Common geography fallback is rejected because planar coordinate evaluation would change geodesic semantics.

## Consequences

The supported distance profile has deterministic unit and backend behavior without SQL interpolation or envelope-only approximation. Full unit URI aliases, ellipsoidal file-store distance, CQL distance syntax, three-dimensional distance and live reference-server differential evidence remain follow-up work.

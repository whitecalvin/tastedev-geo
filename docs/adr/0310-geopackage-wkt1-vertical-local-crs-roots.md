# ADR 0310: GeoPackage WKT1 vertical and local CRS roots

## Status

Accepted for GeoPackage legacy CRS definition activation.

## Context

Legacy `VERT_CS` and `LOCAL_CS` roots were allowlisted but only their generic child syntax was
checked. Their OGC 01-009 `VERT_DATUM` and `LOCAL_DATUM` productions were not recognized, so a root
could omit its datum or unit and still be accepted.

## Decision

- Validate `VERT_DATUM` and `LOCAL_DATUM` as a non-empty quoted name, finite numeric datum type and
  optional single legacy authority. Bound each legacy datum family to 256 elements per document.
- Bound `VERT_CS` and `LOCAL_CS` independently to 256 roots. Require quoted name, matching typed
  datum, legacy `UNIT`, optional one `AXIS`, and optional final legacy authority in exact order.
- Restrict a vertical root axis to `UP` or `DOWN`; retain the standard axis-direction allowlist for
  a local engineering root.
- Decouple child-production tests from permissive CRS wrappers by invoking the bounded child
  validators directly. Complete-root tests now stand independently.

## Verification

Positive tests cover vertical height/depth and local roots with datum/root authorities and optional
axes. Negative tests cover missing unit, wrong datum family or unit keyword, horizontal vertical
axis, reordered/duplicate authority and the 257-root ceiling. The GeoPackage suite passes 100 tests
with one external fixture ignored.

## Consequences

Legacy vertical and local root structures are no longer permissive. Complete WKT1 geographic,
geocentric, projected and compound root productions remain separate work.

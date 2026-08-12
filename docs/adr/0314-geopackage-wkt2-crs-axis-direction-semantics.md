# ADR 0314: GeoPackage WKT2 CRS axis-direction semantics

## Status

Accepted for GeoPackage WKT2 CRS definition activation.

## Context

The WKT parser validated every axis direction token and each CRS coordinate-system type and
dimension, but most profiles did not connect those two facts. A geocentric Cartesian CRS could use
ordinary east/north axes and a projected Cartesian CRS could contain two east-west axes while still
passing structural validation.

## Decision

- Require geographic and ellipsoidal-geodetic coordinate systems to use north, east and, for the
  three-dimensional case, up in axis sequence.
- Require geodetic Cartesian 3D coordinate systems to use geocentricX, geocentricY and geocentricZ.
- Require direct projected Cartesian 2D coordinate systems to contain one north-or-south axis and one
  east-or-west axis in either order.
- Support the polar exception only when both projected axes have the same north or south direction,
  both contain explicit finite meridians, and the meridian values differ.
- Do not impose ellipsoidal directions on spherical geodetic systems. Their valid radial and
  rotational direction forms remain governed by the generic axis production.

## Verification

A focused regression accepts ordinary projected, polar projected and geocentric definitions and
rejects wrong geocentric direction, duplicate horizontal direction families, up in projected 2D,
equal polar meridians and missing polar meridian. The initially over-constrained implementation
rejected an existing valid spherical radial/rotational fixture; that run is excluded and the profile
was corrected. The final GeoPackage suite passes 103 tests with one external fixture ignored, related
Clippy passes with warnings denied, cross-store and server vertical tests pass, and the configured
deployment GeoPackage activates with an unchanged source digest.

## Consequences

WKT2 activation now rejects coordinate systems whose accepted direction tokens are incompatible with
the explicit geodetic, geographic or direct projected profile. Derived-projected and engineering
handedness, axis-name semantics and authority-registry equivalence remain partial. WKT1 direction
combinations are handled separately by ADR 0316.

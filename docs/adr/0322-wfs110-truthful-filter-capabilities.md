# ADR 0322: Truthful WFS 1.1 filter capabilities

## Status

Accepted for WFS 1.1.0.

## Context

The WFS 1.1 capabilities document previously listed only three string functions even though the
same version executed identity, logical, comparison, arithmetic, BBOX, topology, and distance
filters. OGC Filter Encoding 1.1 defines structured Spatial, Scalar, and Id capability sections, and
the target GeoServer source fixture emits those sections. Omitting them made implemented behavior
undiscoverable to standards-driven clients.

## Decision

- Advertise GML Envelope, Point, LineString, and Polygon operands supported by the bounded parser.
- Advertise only implemented BBOX, Intersects, Disjoint, Within, Contains, DWithin, and Beyond
  spatial operators; do not copy unsupported Equals, Touches, or Crosses from broader GeoServer
  configurations.
- Advertise logical operators, the nine implemented legacy comparison names, simple arithmetic,
  and only the three allowlisted one-argument string functions.
- Advertise FID and EID because FeatureId and GmlObjectId are executable through the shared identity
  path.
- Keep WFS 1.0 on its existing partial capability profile until its distinct Filter Encoding 1.0
  capability grammar is implemented and verified.

## Verification

WFS tests verify all newly declared sections, representative operators, FID/EID, and the absence of
unsupported Touches. The complete 64-test WFS suite passes. An authenticated HTTP dispatch test
requests WFS 1.1 capabilities and verifies identity, comparison, and distance declarations. Related
all-target/all-feature Clippy checks pass with warnings denied.

## Consequences

WFS 1.1 clients can now discover the filter subset they can actually execute without overclaiming
the broader reference implementation. WFS 1.0 capability parity and live document differential
remain pending.

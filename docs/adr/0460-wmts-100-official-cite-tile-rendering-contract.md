# ADR 0460: WMTS 1.0 official CITE tile rendering contract

## Status

Accepted for the WMTS core read profile.

## Context

The official WMTS 1.0 suite exposed four independent compatibility boundaries. Capabilities used a
relative legend link, WMTS exceptions used an OWS 1.0 envelope and internal locator spelling, vector
and raster stores with the same public catalog key were treated as ambiguous, and high-zoom polar
tiles could fail while rendering data outside the finite Web Mercator latitude domain. The common
CITE runner also assumed a WFS-specific root marker and exact CTL/EARL cardinality even though CTL
retains suite container nodes that EARL intentionally omits.

## Decision

- WMTS capabilities publish an absolute same-origin WMS legend URL and normative WMTS parameter
  locator spelling.
- WMTS normal and raw-parse errors use the OWS 1.1 exception envelope and required HTTP semantics.
- The catalog resource kind is authoritative when vector and raster registries share a public store
  key. A binding missing from the declared registry remains a fail-closed error.
- Web Mercator and supported transverse-Mercator projections transform through geographic space.
  A world request that cannot be represented by one local projected BBOX omits only that pushdown;
  existing feature and scan ceilings still bound acquisition.
- General CRS conversion remains domain-strict. The map-rendering path alone clamps geographic
  latitude to the finite Web Mercator limit so polar features can be viewport-clipped after
  projection; invalid longitude remains an error.
- The CITE gate requires the exact pinned Suite PASS marker, zero direct/inherited/not-tested/
  warning/best-practice failures, and consistent CTL/EARL leaf results. Extra CTL nodes are accepted
  only when their exact count equals additional CTL passes.

## Verification

Unit regressions cover shared vector/raster store keys, Web Mercator to transverse-Mercator round
trips, bounded world maps over local projections, polar map projection and strict longitude
rejection. An ignored configured-data-dir regression renders representative level-zero, polar and
local-projection WMTS requests as decodable images. The runner marker/cardinality self-tests and
execution policy pass. Fresh isolated candidate r6, verified byte-for-byte after the release build,
passes official ETS WMTS 1.0 version 1.11 in run r9: 62 CTL assertions are accounted for, 45 pass,
17 optional-profile assertions are officially skipped, and direct and inherited failures are zero.

## Consequences

WMTS 1.0 has a current-source local official zero-error checkpoint. It is not release eligible until
all seven suite reports and the runner are bound to one immutable signed candidate and the aggregate
OGC component is independently verified.

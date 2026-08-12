# ADR 0163: WCS spatial slices use native-cell envelopes and bounded axis aliases

## Context

The WCS 2.0 KVP parser accepted only closed two-number `SUBSET` trims using `x`, `y`, `Long`, or
`Lat`. The pinned GeoServer source also parses numeric dimension slices, open trim bounds, projected
`E`/`N` labels, and three common OGC axis URI prefixes. Silently rejecting those spatial requests
left a core compatibility gap, while accepting temporal or custom string dimensions without a
dimension model would be incorrect.

## Decision

Parse spatial subsets into a typed trim-or-slice form. Trim bounds may independently use `*` and
fall back to the published coverage envelope. A numeric slice is validated against that envelope,
expanded to one cell at the native raster resolution, clamped at an edge, transformed when needed,
and snapped to the native grid before the existing pixel and output limits run.

Accept `E`/`N` only for EPSG:3857 coverages, `Long`/`Lat` only for geographic coverages,
and retain the existing `x`/`y` compatibility aliases. Strip only the three URI prefixes observed
in the pinned GeoServer implementation. Reject duplicate normalized axes, non-finite values,
out-of-domain slices, and malformed or string slices with stable WCS exceptions.

Accept the bounded KVP `dimension,crs(...)` grammar but do not apply the dimension CRS. The pinned
GeoServer `WCSDimensionsSubsetHelper` parses and retains this field yet explicitly leaves it unused
when constructing the spatial envelope; observable coordinates therefore remain in the effective
request subsetting CRS. Bound the ignored URI to 256 non-control characters and reject empty,
parenthesized, or multiply-specified values so syntax cannot bypass parser limits.

For the supported description profile, emit pinned GeoServer axis semantics instead of generic
`x y`: EPSG:3857 bounded envelopes use `E N`, EPSG:4326 uses `Lat Long` with latitude-first bounds,
origin, and offset vectors, and CRS84 remains `Long Lat`. Rectified-grid axes are grid coordinates
`i j` in every case. Other projected CRSs retain the conservative generic labels until their
authoritative axis metadata is represented in the catalog.

## Consequences

EPSG:3857 spatial slices, open trims, URI-qualified spatial axis labels, bounded compatibility-only
dimension CRS syntax, and supported description axis order now reach the same bounded raster query
and GeoTIFF path as closed trims. Temporal, elevation, custom string slices, semantic
per-dimension CRS transformation, dateline-wrapping longitude trims, and broader projected CRS
axis metadata remain explicitly unsupported and are not advertised as complete.

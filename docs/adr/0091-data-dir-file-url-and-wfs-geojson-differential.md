# ADR 0091: data-dir file URL and WFS GeoJSON differential

## Status

Accepted for GeoServer-relative Shapefile URLs and bounded WFS 2.0 GeoJSON reads.
Exact DescribeFeatureType typing is completed by ADR 0092; unavailable Shapefile variants remain
partial.

## Context

GeoServer's bundled data directory configures Shapefile stores with `file:data/...` URLs. The
candidate removed the leading `data/` before resolving against the data-dir root, so four existing
stores were incorrectly classified as unavailable. This prevented a same-dataset successful WFS
comparison even though the confined files existed.

## Decision

- Vector `file:` URLs retain the complete relative path and are canonicalized below the configured
  data-dir root. Absolute, escaping, missing, and non-file inputs remain rejected.
- Shapefile PolyLine and Polygon records retain their multipart schema meaning as
  MultiLineString/MultiPolygon even when an individual record has one part.
- Streamed WFS GeoJSON performs a separate bounded/cancellable match-count pass, then streams the
  requested page. It publishes GeoServer-compatible `totalFeatures`, `numberMatched`,
  `numberReturned`, `timeStamp`, CRS name, and `geometry_name` metadata.
- The count pass is capped by the request context. A collection exceeding that bound fails closed
  instead of publishing an incorrect total.
- GeoJSON differential comparison sorts stable feature identifiers, applies coordinate tolerance,
  and ignores only the per-request timestamp value. All feature, geometry, property, CRS, and count
  semantics remain exact.

## Evidence

The current read-only data-dir rehearsal increases the active catalog from 3 to 5 stores and from
3 to 9 resources/layers. Six `sf`/`topp` feature types are truthfully advertised. A captured
`sf:roads` WFS 2.0 GetFeature page has matching status, media type, three feature identifiers,
multipart geometries, properties, CRS, total matched count, and returned count against the
reference server. The committed two-request fixture is now exact for both DescribeFeatureType and
GeoJSON semantics.

## Consequences

Successful same-dataset GeoJSON differential evidence now exists without enabling unavailable
stores. Three stores remain unavailable because their complete resource sets exceed the current
Shapefile profile. GML HTTP streaming and broader successful filter/output fixtures remain pending.

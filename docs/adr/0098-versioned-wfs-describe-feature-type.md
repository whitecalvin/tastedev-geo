# ADR 0098: Versioned WFS DescribeFeatureType

## Status

Accepted for selected core-profile feature types in WFS 1.0, 1.1, and 2.0.

## Context

DescribeFeatureType previously negotiated a request version but always emitted a WFS 2.0/GML 3.2
schema and media type. GeoServer's older profiles use the base GML namespace, `_Feature`
substitution group, version-specific GML schema files, and legacy multipart property type names.

## Decision

- WFS 2.0 imports GML 3.2.1, uses `gml:AbstractFeature`, and returns
  `application/gml+xml; version=3.2`.
- WFS 1.1 imports GML 3.1.1 `base/gml.xsd`; WFS 1.0 imports GML 2.1.2 `feature.xsd`.
  Both use the base GML namespace, `gml:_Feature`, legacy multi-line/multi-polygon property types,
  and `text/xml`.
- Namespace selection, safe physical schema hints, geometry-first ordering, cardinality, escaping,
  and output bounds remain shared.
- The HTTP adapter obtains its media type from the same version negotiation function as the schema.

## Evidence

Unit tests assert both legacy schema imports, namespaces, substitution groups, multipart types, and
media types. Live same-data captures for `sf:roads` compare all three versioned schemas exactly.
Together with GetFeature and hits fixtures, the success suite passes all 13 status, media-type, and
semantic-body comparisons.

## Consequences

Older WFS clients receive schemas consistent with their negotiated GML encoding. Default
multi-namespace import documents, broader PostGIS/GeoPackage physical precision, and full
version-specific conformance suites remain separate evidence.

# ADR 0094: WFS GML publication parity

## Status

Accepted for the WFS 2.0 core-profile GML success path.

## Context

The bounded GML stream used a synthetic `feature` namespace and omitted CRS and deterministic
geometry identifiers. GeoServer publishes the selected catalog prefix and namespace, places the
geometry property first, and annotates the top-level geometry with CRS, dimension, and stable GML
identifiers. Live XML also contains request-specific timestamps and deployment-specific schema
locations, while numeric properties can use different but equivalent lexical forms.

## Decision

- Request planning remains datastore-independent. After type validation, the service adapter binds
  the selected `PublishedFeatureType.namespace_uri` into the plan.
- GML uses the public type prefix, bound namespace URI, exact collection counts, timestamp, and an
  `xsi:schemaLocation` boundary. The schema location points at the public OGC schema; deployments do
  not leak a reference-server origin.
- The geometry property is emitted before non-geometry properties. Top-level geometries carry the
  schema CRS as an OGC URN, dimension, and `{feature-id}.{geometry-property}` ID. Collection members
  append a deterministic one-based suffix.
- XML differential comparison still requires identical expanded names, attributes, cardinality,
  IDs, text, and coordinates. Only timestamp/schema-location values and equivalent finite numeric
  lexical forms are normalized. Integer normalization uses 128-bit parsing before floating-point
  parsing so distinct large integers cannot collapse through rounding.

## Evidence

WFS and comparator unit tests cover 2D/3D geometry annotations, multipart identifiers, missing
attribute detection, timestamp/schema-location normalization, and large-integer distinction.
`tools/test-wfs-success.ps1` captures and compares the same `sf:roads` data for
DescribeFeatureType, GeoJSON, and default WFS 2.0 GML; all three status, media-type, and semantic
body comparisons pass.

## Consequences

Default WFS 2.0 GML is now live-differential evidence rather than an inferred contract. ADR 0095
subsequently adds filtered/projected fixtures, and ADR 0096 adds WFS 1.0/1.1 GML encodings.
Backend-native count optimization and broader conformance remain separate work.

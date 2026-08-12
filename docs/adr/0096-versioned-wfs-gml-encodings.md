# ADR 0096: Versioned WFS GML encodings

## Status

Accepted for WFS 1.0, 1.1, and 2.0 core-profile feature reads.

## Context

WFS versions do not share one wire-level GML collection. WFS 2.0 uses the 2.0/3.2 namespaces,
`wfs:member`, collection match/return counts, OGC URN CRS names, and GML 3.2 curve/surface names.
WFS 1.1 uses the base WFS/GML namespaces, one `gml:featureMembers` container,
`numberOfFeatures`, `urn:x-ogc` CRS names, and GML 3.1 multi-line/polygon names. WFS 1.0 uses
`gml:boundedBy`, one `gml:featureMember` per feature, `fid`, HTTP EPSG identifiers, and GML2
`coordinates` with explicit separators.

## Decision

- The planned WFS version selects root namespaces, metadata attributes, member framing, feature ID
  attribute, geometry vocabulary, SRS spelling, coordinate encoding, and media type.
- All versions retain bounded count preflight and per-feature HTTP chunks. WFS 1.0 emits its
  bounded-by prefix once; WFS 1.1 keeps the feature-members container open across feature chunks.
- WFS 1.0 polygon rings use `outerBoundaryIs`/`innerBoundaryIs` and GML2 coordinates. WFS 1.1 and
  2.0 use `exterior`/`interior` and position lists.
- Public catalog namespace binding, projected-schema serialization, output limits, validation,
  cancellation, and late-error handling remain shared across versions.

## Evidence

WFS unit tests directly assert the version-specific roots, members, IDs, SRS forms, geometry names,
and coordinate encodings. The same `sf:roads` data has exact semantic live differentials for WFS
1.0, 1.1, and 2.0 GML alongside projected and filtered WFS 2.0 requests. The eight-request success
suite passes every status, media type, and body comparison.

## Consequences

The three advertised WFS versions no longer return a WFS 2.0 document under older-version media
types. Broader geometry fixtures, version-specific DescribeFeatureType documents, and the full OGC
conformance suites remain separate evidence.

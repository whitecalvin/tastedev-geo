# ADR 0095: WFS projection and numeric-filter boundary

## Status

Accepted for core-profile vector reads.

## Context

Two independent defects blocked a same-data filtered/projected GML request. Scale-zero DBF numeric
fields use an `Integer64` physical schema hint but retain the portable `Float64` representation, so
an integer CQL literal was rejected. Separately, stores returned projected values correctly while
WFS serializers used the original schema and recreated unrequested properties as null elements.

## Decision

- A `Float64` comparison may accept an `Int64` literal only when converting it to `f64` and back
  through `i128` proves exact representation. The same checked value is used for evaluation.
  Precision-losing integers remain invalid.
- Both buffered and streaming WFS serializers use the projected schema that already validated each
  returned feature. The original schema remains limited to query validation and lowering.
- Projection behavior is shared by GeoJSON, CSV, and GML; serializers cannot synthesize omitted
  attributes.

## Evidence

The datastore contract test accepts `2` against `2.0` and rejects `9007199254740993` for a float
comparison. WFS unit and clippy checks pass. The same `sf:roads` data now has six successful live
differentials: DescribeFeatureType, GeoJSON, default GML, projected GML, filtered GML, and combined
filtered/projected GML. Every status, media type, and semantic body comparison passes.

## Consequences

DBF scale-zero filters interoperate without silently rounding large integers, and projection is an
observable output contract rather than only a datastore optimization. WFS 1.x encodings and a
broader matrix of operators and stores remain separate release evidence. ADR 0096 subsequently
adds live-differential WFS 1.0/1.1 encodings.

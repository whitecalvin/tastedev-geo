# ADR 0580: Keep WFS 1.0 schema and null output within the GML 2 contract

## Status

Accepted locally after preserved Attempt 49.

## Context

The final ordered OGC confirmation passed WMS 1.1 and WMS 1.3, then stopped in WFS 1.0. Six direct
failures validated the default all-namespace `DescribeFeatureType` wrapper. The SF feature schemas
declared Curve and Surface hints, and the shared type mapper emitted GML 3-only property types even
though WFS 1.0 imports GML 2.1.2. Eight more direct failures validated CDF comparison/null features.
Those fixture elements are optional but are not declared nillable, while the serializer emitted
`xsi:nil` for missing database values.

## Decision

- For WFS 1.0 and WFS 1.1 schema output, lower Curve to `gml:LineStringPropertyType` and Surface to
  `gml:PolygonPropertyType`. Keep existing legacy MultiCurve/MultiSurface lowering.
- For legacy WFS output, omit a nullable property whose value is absent or null. Do not infer XML
  Schema `nillable=true` from datastore nullability.
- Keep WFS 2.0 explicit `xsi:nil` behavior and feature-local `xmlns:xsi` declarations unchanged.
- Preserve Attempt 49 and diagnose it offline. Never splice its passing WMS reports into another
  candidate set and never automatically retry an official suite.

## Consequences

Focused Debug and Release regressions cover both fixes and the WFS 2.0 non-regression. Full workspace
Debug/doc tests, all-feature/all-target Clippy and the workspace Release build pass. Because Rust
source changed, the Attempt 49 candidate is invalidated. A new clean source-bound candidate and a
separately authorized full ordered seven-suite confirmation are required before OGC conformance can
leave HOLD.

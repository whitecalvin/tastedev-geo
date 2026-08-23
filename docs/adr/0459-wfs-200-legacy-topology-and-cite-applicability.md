# ADR 0459: WFS 2.0 legacy topology reads and CITE applicability

## Status

Accepted for the WFS core read profile.

## Context

The official WFS 2.0 suite exposed two GetFeature failures for the deployed `poly_landmarks`
Shapefile. Its forty-fifth record is structurally bounded and safely decodable, but contains legacy
self-touching polygon topology. The read path applied mutation-grade topology validation and rejected
the entire response. A later zero-error suite run also showed that the official result tree contains
skipped assertions for optional profiles that the candidate does not advertise.

## Decision

- Read-only WFS publication accepts source geometry only after structural validation: finite bounded
  coordinates, supported shape structure, safe dimensions and serialization invariants remain
  mandatory. It does not rewrite or silently discard structurally safe legacy topology.
- Geometry created or changed through mutation paths continues to require strict topology validation.
- Join property paths retain their source separator while each QName segment is checked against the
  request namespace and published catalog namespace before lowering.
- `GetFeatureWithLock` continues to support only passive `RESOLVE=none`.
- The CITE execution gate requires the exact pinned official suite PASS marker, reconciled CTL and
  EARL accounting, at least one applicable pass, and zero direct, inherited, not-tested, warning or
  best-practice failures. CTL-only container nodes are permitted only when every extra node is a pass;
  official skips must agree in both representations. Skips are applicability evidence and are never
  converted into passes or hidden.

## Verification

The external data-dir regression exercises both GET and POST GetFeature against `poly_landmarks` and
returns a bounded WFS FeatureCollection. Parser, namespace, join and lock regressions pass. Workspace
formatting, all-target/all-feature Clippy with warnings denied, all-feature unit tests and documentation
tests pass. Fresh isolated release candidate r15 passes official ETS WFS 2.0 version 1.43 with 1,209
total assertions, 555 applicable passes, 654 official skips, and zero direct or inherited failures.
CTL and EARL leaf counts agree; CTL container nodes are reconciled by the fail-closed execution gate.

## Consequences

WFS 2.0 has a current-source local official zero-error checkpoint without rejecting safe legacy source
data. It remains diagnostic rather than release eligible until the report and runner are bound to the
same immutable signed candidate as every other required suite and the aggregate OGC component is
independently verified.

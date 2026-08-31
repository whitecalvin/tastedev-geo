# ADR 0526: WFS 2.0 full-applicability fixture boundary

## Status

Implemented and locally verified. Official attempt 18 has not been built or executed.

## Context

The preserved attempt 17 result is 183 total, 158 passed, zero failed and 25 applicability skips.
Twenty-four skips result from missing fixture applicability: an alternate CRS, actual nil values,
curve and polygon operands, temporal values and a usable pair of spatial-join properties. The last
skip is not a fixture condition: ETS 1.43 hard-gates
`LockFeatureTests#lockFeatureWithLockIdAndQuery` to WFS 2.0.2, while the fixed release profile is
WFS 2.0.0.

## Decision

- WFS capabilities advertise a transform-supported alternate CRS and the implemented LineString,
  Curve and Polygon operands.
- PostGIS geometry metadata is mapped to precise Point, Curve, Surface and multi-geometry schema
  hints so DescribeFeatureType exposes joinable application-schema types.
- Nullable null properties are emitted explicitly with `xsi:nil="true"`.
- A fresh attempt-local initializer adds deterministic date/dateTime values and actual nil rows to
  two sf0 feature types. A fail-closed data-directory preparer adds matching temporal metadata,
  confines changes to `.runtime`, rejects links and repeated application, and creates a binding
  manifest.
- The fixture initializer is a required read-only Compose mount. Its path and all preparation tools
  are included in the candidate execution-tool binding.
- The accounting contract records 24 fixture-closable skips and one 2.0.2-only skip. Under the
  unchanged 2.0.0 profile, 182/0/1 is the maximum valid result; 183/183 requires a separately
  reviewed 2.0.2 profile and cannot be inferred from fixture changes.

## Consequences

The full-applicability static contract, formatting, workspace/all-target/all-feature Clippy with
warnings denied, workspace all-feature tests and doc tests pass. Applicability policy and component
evidence remain unchanged until a separately authorized, fresh zero-state attempt observes the new
cardinality. No attempt 18 candidate, fixture, container, volume or official suite was created or
executed.

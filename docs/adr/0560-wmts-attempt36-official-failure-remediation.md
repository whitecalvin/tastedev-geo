# ADR 0560: Attempt 36 preserves the first official failure and closes four WMTS applicability gaps

## Status

Accepted on 2026-08-31 for local remediation. A new official run is not authorized by this ADR.

## Context

Attempt 36 passed the pinned source-identity check, materialized and verified all five TEAM Engine
runner archives exactly once, built one source-bound optimized candidate, started one zero-state
fixture and passed authenticated preflight. The official WMTS 1.0 suite then ran exactly once and
reported 62 total, 53 pass, 1 direct failure, 4 inherited failures and 4 applicability skips.

The direct failure was the unsupported `AcceptFormats` response media type. The update-sequence
group was skipped because a current value of `0` makes the ETS-derived predecessor `/`, which the
ETS numeric assertion cannot order. The remaining skips require a layer with at least two sample
dimensions and a layer link containing `TileMatrixSetLimits`.

## Decision

- Unsupported WMTS GetCapabilities `AcceptFormats` exceptions use `application/xml`; other WMTS
  exception responses retain the existing `text/xml` compatibility contract.
- A newly bootstrapped WMTS runtime starts at update sequence `1`, making `0`, `1` and `2` valid
  ordered predecessor/current/successor probes.
- A dimensioned feature layer receives Web Mercator tile limits derived from its clamped geographic
  bounds. Non-dimensioned feature layers remain without limits so both ETS applicability branches
  stay executable.
- The isolated full-applicability fixture supplies TIME and ELEVATION dimensions, and authenticated
  preflight fails closed unless at least two dimensions and `TileMatrixSetLimits` are advertised.

## Verification and consequences

Targeted WMTS planning and server regression tests pass, including unsupported-format media,
sequence ordering and finite projected limits. PowerShell syntax validation passes. Attempt 36,
its container, volume, network, logs and result artifacts remain preserved and were not retried.
The official 62/62 gate remains HOLD until a separately approved zero-state Attempt 37 runs once.
GitHub workflows, signing, deployment and revision 4 were not executed.

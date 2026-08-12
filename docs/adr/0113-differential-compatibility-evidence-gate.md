# ADR 0113: Core differential compatibility evidence is explicit and fail-closed

## Context

Live differential tools existed for selected WFS, WCS, WMTS, and WMS requests, but their aggregate
coverage and the missing release dimensions were not machine-readable. A passing selected suite
could therefore be mistaken for complete core-profile compatibility.

## Decision

Track executable and pending evidence in `docs/differential-compatibility-matrix.json`. Executable
rows name a repository runner, an unambiguous pass marker, and the request count. The verifier
requires WMS, WFS, WMTS, and WCS coverage plus success, error, error-boundary, authorization, and
known-difference approval dimensions. It validates every runner before execution.

Pending environment, coverage, or approval rows keep the aggregate gate at HOLD. Release-evidence
mode fails non-zero until no pending row remains. A fixture integrity check is not accepted as a
live candidate comparison.

## Consequences

The current 40 live requests are reproducible selected evidence, not proof of the entire profile.
WMS GetMap success uses two common raster layers and the ColorMap legend passes; RGB coverage
thumbnail legend pixel parity remains pending.
WFS has six live error/boundary cases and the cross-service corpus adds nine more. Resource-limit,
cancellation, and identical-policy authorization corpora, followed by explicit known-difference
review, are required before PASS.

# ADR 0497: WMS visual differentials compare current live images

## Status

Accepted on 2026-08-27; four standalone runners and clean digest-bound parity verified.

## Decision

Restore DIFF-004, DIFF-006, DIFF-011, and DIFF-012 through one bounded WMS image comparison
foundation and four explicit matrix entrypoints. Capture the current authenticated reference and one
isolated candidate directly instead of accepting stale filesystem fixtures. Require HTTP 200,
`image/png`, exact base media type parity, successful decoding, and the case-specific image policy.

The BLANK exception image uses zero changed pixels, zero mean absolute error, and SSIM 1.0. Raster
GetMap and both raster legends retain the accepted policy: changed fraction at most 0.90, mean
absolute error at most 2.0, and SSIM at least 0.97. Response bodies remain under the shared eight-MiB
limit, exist only in the runner-owned temporary directory during comparison, and are deleted after
each comparator call. A failed comparison emits the fixed FAIL marker and a fixed terminating
category; wrapper output is never captured into an ambiguous PowerShell return-value array.

## Verification and consequences

Self-tests enforce each exact request cardinality and reject a changed image dimension. Source
closure requires all five request identities, thresholds, response-header streaming, detail markers,
counts, and PASS markers. Live diagnostics pass DIFF-004 1/1, DIFF-006 2/2, DIFF-011 1/1, and
DIFF-012 1/1. These cases are individually verified; the aggregate matrix remains HOLD for the
separately tracked cases. Clean source/digest-bound replay also passed all 5/5 requests from revision
`9ef659747aca7db7e9b9d32b7e316d41d88abf74` with candidate digest admission enabled.

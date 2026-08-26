# ADR 0498: WCS and WMTS binary differentials use current live responses

## Status

Accepted on 2026-08-27; four standalone runners and clean digest-bound parity verified.

## Decision

Restore DIFF-002, DIFF-003, DIFF-014, and DIFF-017 through one bounded coverage/tile comparison
foundation and four explicit entrypoints. Capture the current authenticated reference and one
isolated candidate directly. WCS compares six GeoTIFF variants with numeric tolerance `1e-9`:
full coverage, spatial subset, scale factor, output CRS, scalar coverage, and range subset. WMTS
compares two KVP PNG tiles and two REST PNG tiles with changed fraction at most 0.90, mean absolute
error at most 2.0, and SSIM at least 0.97.

The matrix-level 25 boundary requires HTTP 400, base media type `text/xml`, exact media parity, and
semantic OGC exception parity. The `text/xml` value is part of the preserved reference metadata and
was confirmed by both current live servers; it is not a tolerance adjustment. All response bodies
use the shared eight-MiB ceiling, exist only in the runner-owned temporary directory during
comparison, and are deleted afterward. Failures emit fixed categories without endpoint or body data.

## Verification and consequences

Self-tests enforce exact cardinality and reject a changed comparison dimension. Source closure binds
all request identities, numeric/image comparators, detail markers, counts, and PASS markers. Live
diagnostics pass DIFF-002 6/6, DIFF-003 2/2, DIFF-014 1/1, and DIFF-017 2/2. These cases are
individually verified; the aggregate matrix remains HOLD for the separately tracked cases. Clean
source/digest-bound replay also passed all 11/11 requests from revision
`b7a260e320fb95f2d7bfe32078d68d27d75081e5` with candidate digest admission enabled.

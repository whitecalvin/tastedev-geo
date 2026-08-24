# ADR 0476: WMS 1.3 advertised legend and BLANK contracts

## Context

The exact `98de16b` candidate preserved 17/17 live differential parity and passed the first official
WMS 1.1 suite 88/88. Its fresh non-resumable candidate set then stopped in WMS 1.3 with 212 passes,
three direct failures and seven inherited failures. Two failures showed that advertised 20x20
ColorMap LegendURL requests returned expanded 22x122 and 22x182 images. The third required a
transparent WMS 1.3 BLANK PNG when `TRANSPARENT=TRUE` was supplied without an explicit background.

The configured differential BLANK fixture has a distinct contract: it explicitly supplies
`BGCOLOR`, and the reference paints that background opaquely. The direct ColorMap differential
fixture requests 32x24 and the reference expands it to include bounded entry bands.

## Decision

Return exact 20x20 ColorMap images for the dimensions published by Capabilities. Preserve the
expanded entry-band renderer for other requested sizes, including the 32x24 differential fixture.
For WMS 1.3 BLANK exceptions, honor transparent PNG alpha when no explicit `BGCOLOR` was supplied;
when the caller explicitly selected a background, preserve the configured reference's opaque
background. The WMS 1.1 versioned transparency decision from ADR 0475 remains unchanged.

All paths retain the existing dimension, generated-pixel, output-byte and entry-count ceilings.

## Verification

Focused WMS unit tests cover exact 20x20 ColorMap output, expanded non-advertised output and both
WMS 1.3 BLANK background cases. The WMS 1.3 BLANK differential remains pixel-exact. The 32x24
ColorMap differential passes with SSIM `0.9999962357405578` and mean absolute error
`0.07735697018533441`. A standalone official WMS 1.3 diagnostic passes 222/222 with zero direct or
inherited failures. `git diff --check`, workspace formatting, all-target/all-feature Clippy with
warnings denied, workspace unit tests and documentation tests pass.

## Consequences

The failed `98de16b` candidate-set directory remains preserved, non-resumable and release-ineligible.
Neither its WMS 1.1 result nor the standalone WMS 1.3 diagnostic may be spliced into another set. A
new clean commit, regular release binary, environment identity, 17-case differential run and fresh
complete seven-suite candidate set are required. Push, hosted workflow, signing and operator-manual
revision 4 remain unexecuted.

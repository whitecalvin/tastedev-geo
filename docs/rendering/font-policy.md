# Deterministic font policy

The initial rendering core profile uses the 8×8 basic bitmap glyph set supplied by `font8x8` 0.3.1 under the MIT license. Glyph metrics, bitmaps, placement order, and collision boxes therefore do not depend on host fonts, locale, font discovery, or operating system rasterizers.

Only characters present in the fixed basic set are rendered. Missing glyphs are a request-visible rendering error rather than a silent font substitution. Additional Unicode and production cartographic fonts require an explicit bundled-font profile with license provenance, pinned file hashes, shaping behavior, fallback order, and golden-image evidence.

The current profile uses command order as label priority, fixed 8×8 metrics, rectangle collision rejection, and the request pixel-operation/label-count limits. Host font directories are never consulted.

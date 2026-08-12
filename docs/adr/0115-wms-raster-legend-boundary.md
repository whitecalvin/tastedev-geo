# ADR 0115: Raster legends are bounded but visual parity remains separate

## Context

The WMS legend path sent every symbolizer through the vector command renderer. A parsed
`RasterSymbolizer` therefore failed before encoding, even though raster GetMap and WMTS rendering
were operational. Live replay also showed that GeoServer's RGB checker and color-map legend layout
are not equivalent to an arbitrary fixed-size swatch.

## Decision

Render raster-only legend rules through a dedicated bounded RGBA path. Color-map entries produce
GeoServer-compatible 36-pixel entry bands with bounded interpolation and border; channel-selected raster styles produce a deterministic checker. The
existing width, height, pixel, command, encoder-output, and JPEG quality limits remain in force.
Mixed raster/vector rules fail closed until their composition contract is defined.

Keep functional raster legend support distinct from visual compatibility. The reference fixtures
and strict image comparator remain unchanged, and current raster legend pixel parity stays pending.

## Consequences

Raster GetLegendGraphic now returns a bounded PNG/JPEG rather than `RenderFailure`, with unit
regressions for generated dimensions and limits. The four-entry ColorMap fixture passes the image
policy; RGB coverage-thumbnail parity remains pending. Separately, two common raster GetMap
requests provide live WMS success evidence using the same layers already proven through WMTS.

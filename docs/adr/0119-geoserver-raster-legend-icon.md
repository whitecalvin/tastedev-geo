# ADR 0119: Default raster legends reproduce the GeoServer source algorithm

## Context

The candidate used an arbitrary two-color four-pixel checker for a raster symbolizer without a
color map. The captured reference icon looked data-derived at thumbnail scale, but inspection of
the pinned GeoServer source identified `RasterLayerLegendHelper.drawRasterIcon` as the actual
contract. It draws a fixed geosilk-style icon and does not read coverage samples.

## Decision

Reproduce that bounded algorithm: fill with `#5e72be`, draw alternating 2-by-2 `#a2c0eb` cells,
overlay a diagonal transparent-to-alpha-100 blue gradient, and overwrite the perimeter with a
one-pixel pure-blue border. Compute the gradient using checked integer arithmetic and retain all
existing width, height, pixel, encoded-output, and JPEG limits.

Keep color-map legends on their separate entry-band path. Do not couple default legend rendering
to a datastore because the reference implementation does not do so.

## Consequences

The 32-by-24 live RGB fixture passes the established image policy with SSIM above 0.99997 and mean
absolute error below 0.133. Small one-level channel differences from Java2D gradient quantization
remain within the pre-existing visual threshold and are visible in reported metrics; no tolerance
was changed. A unit regression fixes representative border, light-cell, and dark-cell pixels.

# ADR 0013: WMS request and render boundary

## Status

Accepted for the WMS core profile.

## Decision

WMS KVP parsing produces a typed, datastore/style/render-neutral plan. WMS 1.1.1 decodes BBOX in east/north order; WMS 1.3.0 uses the CRS authority axis order. Internally all envelopes remain XY/east-north.

Layer and style lists have equal cardinality. An empty style selects the catalog default; named layers and styles must exist. Width, height, pixel count, layer count, DPI, numeric finiteness, image format, background color, and output size are bounded before data access.

The reference GeoServer request reader preserves `TRANSPARENT=true` independently of the requested format, while the JPEG producer advertises no transparency. The typed plan therefore preserves the flag and the JPEG encoder flattens the canvas over the requested background. GeoServer tests also accept six hexadecimal `BGCOLOR` digits without a `0x` or `#` prefix, so all three forms are accepted.

## Consequences

- Protocol axis order cannot leak into internal geometry storage.
- JPEG transparency is not rejected at parsing time and never produces an alpha channel.
- Unsupported catalog resources and request limits become stable OGC exception categories before rendering.

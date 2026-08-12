# ADR 0118: WMTS tile validity includes layer-specific matrix limits

## Context

The reference WMTS capabilities advertises the `EPSG:900913` matrix set through level 30 and
publishes `TileMatrixSetLimits` for each layer. The candidate advertised only levels 0 through 24
and validated only global square matrix coordinates. A level-25 request outside a coverage extent
was therefore rejected as an unknown matrix instead of the reference `TileOutOfRange` error.

## Decision

Model an optional Web Mercator extent on each WMTS layer. Coverage extents are transformed from
their native CRS during runtime assembly, then converted to inclusive row and column limits for
each level. Validate global row/column bounds first, followed by layer column and row bounds, and
preserve the exact failing locator. Advertise levels 0 through 30 and emit per-layer
`TileMatrixSetLimits` whenever a validated coverage extent is available.

Layers without a discoverable extent retain global matrix validation and do not advertise invented
limits. Invalid, non-finite, reversed, or non-overlapping extents fail capabilities validation.

## Consequences

The captured level-25 coverage request now matches the reference HTTP status, media type, exception
code, locator, and message category. The existing level-0 global row boundary remains compatible.
This closes the tracked upper-matrix differential but does not claim support for the reference's
additional EPSG:4326 matrix set.

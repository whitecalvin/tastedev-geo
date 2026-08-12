# ADR 0070: WMTS style identity, optional cache, and raster reprojection

## Status

Accepted.

## Decision

- A published WMTS layer carries its actual catalog default style. Empty `STYLE` selects that
  style, and a non-empty value must match it.
- Legacy GeoServer layer style IDs are resolved through bounded style metadata XML before the
  active catalog is published.
- `GetTile` can render directly when no file cache is configured. When a cache is configured, the
  existing bounded read-through and single-flight path remains authoritative.
- WMS raster acquisition keeps the datastore query in the coverage native CRS. For a supported
  output CRS, WMS inverse-transforms the bounded output grid, clips the native query to the
  coverage envelope, applies nearest-neighbour sampling, and represents pixels outside the
  coverage as missing sparse chunks so the renderer produces transparency.
- Standard SLD `Title` and `Abstract` metadata are accepted within the existing bounded XML
  parser but are not confused with executable symbolizer parameters. An omitted `ColorMap` type
  uses the SLD default ramp and linearly interpolates color channels and opacity.
- Raster input and work-limit failures retain stable public error categories; request values and
  filesystem locations are never included in diagnostics.

## Evidence and limits

- WMTS and WCS capabilities now include their required common namespaces and query-aware KVP
  operation endpoints. WCS advertises only the implemented KVP and GeoTIFF profiles.
- Unit and vertical tests cover real default-style advertisement/planning, cache-optional PNG
  rendering, cached rendering, native-window reprojection, transparent pixels outside a coverage,
  standard style metadata, and default color-map ramp interpolation.
- Two captured reference WMTS level-zero tiles and the candidate now return PNG successfully. The
  bounded gate uses `changed_fraction <= 0.90`, mean absolute RGBA error `<= 2.0`, and global SSIM
  `>= 0.97`; these tolerate widespread one-channel ramp rounding while rejecting structural or
  material color drift. The imagery fixture measured SSIM `0.9759049743`/MAE `0.1288757324`, and
  the ramp fixture measured SSIM `0.9878517941`/MAE `1.7589874268`.
- Bilinear/cubic resampling, metatiling, arbitrary CRS pairs, regional SSIM, and broader WMTS
  dimensions remain follow-up work.

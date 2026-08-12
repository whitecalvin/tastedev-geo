# ADR 0102: GeoTIFF dimension-bomb boundary

## Status

Accepted for local GeoTIFF and remote COG decoding.

## Context

A small compressed or forged TIFF can declare dimensions whose decoded sample allocation is much
larger than the source file. File-size limits alone do not defend this boundary.

## Decision

- Read dimensions and sample layout under decoder metadata/intermediate-buffer limits.
- Before overview discovery or sample decoding, compute width × height × bands × bytes-per-sample
  with checked integer arithmetic.
- Reject overflow or decoded size above `max_source_bytes` as `RasterLimitExceeded`.
- Apply the same decoder limits again when reading the selected image.

## Evidence

A dynamic regression creates a valid georeferenced 1×1 RGB TIFF, changes only its IFD dimensions
to 65,535×65,535, and proves that a 1 MiB policy rejects it before sample decoding. The
store-geotiff all-target clippy gate passes with warnings denied and the regression passes.

## Consequences

Tiny files cannot trigger unbounded base-image allocation through forged dimensions. Overview
count, IFD value, intermediate buffer, query pixel, and WCS output limits remain independently
enforced. Broader malformed compression corpora and native decoder fuzzing remain part of the
security gate.

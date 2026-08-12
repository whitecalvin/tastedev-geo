# ADR 0071: GeoTIFF semantic differential

## Status

Accepted.

## Decision

- Binary capture fixtures are stored as raw bytes; they never pass through text decoding,
  redaction, or UTF-8 normalization.
- GeoTIFF comparison decodes bounded files and compares dimensions, color/sample type, decoded
  scalar values, affine georeferencing, and the core geographic/projected CRS key.
- Compression, byte order, strip layout, metadata ordering, and equivalent ModelTransformation
  versus PixelScale+Tiepoint encodings do not constitute compatibility differences.
- ModelTransformation and PixelScale+Tiepoint are normalized to the same six-value affine model.
  The core profile accepts spatial/scalar numeric error up to `1e-9`.
- Missing georeferencing, missing/unsupported CRS keys, sample cardinality/type changes, malformed
  files, unsupported scalar types, or values beyond tolerance fail closed.

## Evidence and limits

- The captured `nurc__Img_Sample` WCS 2.0.1 GeoTIFF response matches the reference across
  1,763,502 decoded samples with zero sample and affine error.
- Live native-grid subset and `SCALEFACTOR=0.5` fixtures also match every decoded sample and their
  normalized affine/CRS metadata. The implementation snaps geographic subset intervals to the
  native pixel grid, truncates scaled dimensions like the reference, and uses a dedicated
  upper-left grid-nearest datastore policy so WMS pixel-center rendering remains unchanged.
- `tools/test-wcs-coverages.ps1` starts an isolated candidate, captures the declared manifest, and
  applies the semantic gate.
- The live `OUTPUTCRS=EPSG:3857` fixture matches all 1,763,502 channel samples and its dimensions,
  normalized affine, and CRS. The candidate reproduces the reference GeoTools adaptive warp-grid:
  a `0.333` source-pixel tolerance, bounded recursive row/column subdivision, integer grid-step
  fitting, `f32` node storage, and bilinear node interpolation before nearest sample selection.
- Warp grids are capped at 1,048,576 nodes and recursion depth 20. Images below the GeoTools
  subdivision domain use bounded exact coordinate transformation instead.
- Additional scalar types are covered by unit/vertical encoding tests, but live differential
  fixtures for scalar and range subset remain to be expanded. The four-fixture live gate covers
  native, subset, scale, and output reprojection paths.

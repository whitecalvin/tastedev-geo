# ADR 0453: Capability-faithful local raster feature information

## Status

Accepted.

## Context

Local raster layers could render maps but GetFeatureInfo required an opaque external feature-info delegate. The official WMS 1.3 suite therefore exposed an artificial difference between vector layers, delegated remote rasters and locally readable raster stores. Mixed local vector/raster queries also lacked one deterministic response contract.

## Decision

- Prefer the existing opaque delegate when the store advertises `RasterFeatureInfo`.
- Otherwise require the ordinary schema, raster-window and band-selection capabilities and read a bounded one-pixel window at the requested map coordinate.
- Validate the requested CRS, clipped extent, schema, band selection, byte length, numeric type and nodata values before producing a hit.
- Decode all supported raster sample types explicitly as little-endian values and never infer a missing capability.
- Normalize local raster samples and local vector results into the same ordered hit model and reuse the bounded text, HTML, JSON and GML encoders.
- Keep opaque external delegate responses on their dedicated all-raster path; do not reinterpret or aggregate untrusted upstream documents.

## Consequences

Local raster and mixed local vector/raster GetFeatureInfo requests now have bounded-memory, cancellation-aware and deterministic behavior without datastore-specific coupling in the WMS protocol layer. Stores that cannot provide the required capabilities fail closed. Exact real data_dir raster and tiger-ny integration requests and the official WMS 1.3 r15 suite pass.

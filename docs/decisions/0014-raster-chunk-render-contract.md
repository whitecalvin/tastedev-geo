# ADR 0014: Raster chunk and rendering contract

## Status

Accepted for the core profile.

## Decision

- `RasterChunk.data` is a tightly packed, row-major scalar buffer without row padding.
- Multi-byte integer and floating-point samples are little-endian. Store adapters convert source byte order before publishing chunks.
- Every chunk is validated against the negotiated `RasterQuery`; overlapping required-band chunks, incomplete required bands, non-finite samples and inconsistent data types fail closed.
- Rendering is bounded by output pixels multiplied by required channels as well as encoder and raster operation limits.
- The initial `RasterSymbolizer` profile supports overall opacity, RGB channel mapping, single-band grayscale and ordered color-map entries. No-data samples become transparent.
- Mixed vector/raster layers are rendered into transparent RGBA stages and integer source-over composited in request order under an aggregate pixel-work budget. Label collision bounds persist across every vector stage even when raster stages intervene. Contrast enhancement supports positive deterministic gamma for RGB/gray and request-window valid-sample min/max normalization for gray; its extra scan is counted in the sample-work budget and unsupported Normalize combinations or constant windows fail closed. Histogram equalization, shaded relief and interpolation beyond the store-negotiated resampling method remain explicit compatibility gaps.
- Remote COG access is HTTPS-only and exact-host allowlisted. URLs with credentials, query strings or fragments, redirects, proxies, non-public DNS results, non-206 responses, inconsistent range metadata and oversized objects fail closed. DNS is resolved before the request and the selected public address is pinned for that client.
- The range reader bounds object size, request count, range size, cached range count and request duration. TIFF decoder limits remain independently enforced. Local chained TIFF IFD overviews are accepted only when dimensions strictly decrease and band/sample layouts match; the coarsest overview that still satisfies requested resolution is selected.

## Consequences

The service and renderer do not depend on GeoTIFF-native byte order or decoder-owned buffers. Backends pay a normalization cost but every consumer receives one deterministic, portable representation. Unsupported raster styling cannot silently fall back to an incorrect visualization. Each metadata/decode reopen receives a fresh bounded HTTP budget; a future shared cache must preserve the same DNS, redirect and aggregate-resource guarantees.

# ADR 0162: WCS GeoTIFF responses use bounded file-backed streaming

## Context

`GetCoverage` collected every raster chunk, allocated a second assembled sample buffer, encoded the
complete TIFF into another in-memory vector, and only then returned a buffered HTTP body. Output
size checks occurred after encoding, so the encoded allocation could exceed the configured limit
before rejection.

## Decision

Consume the bounded datastore stream one chunk at a time into a validated fixed-size sample
assembler and discard each chunk immediately. Reject duplicate, missing, unknown-band, mistyped,
out-of-range, overflow, and raw-size-limit conditions. For reprojection, release the source sample
buffer before encoding the transformed samples.

Encode TIFF directly into an anonymous operating-system temporary file through a `Write + Seek`
adapter that rejects writes and seeks beyond `max_output_bytes` before allocation or publication.
Rewind the completed file and let an independent producer read 64 KiB chunks into a two-item
channel; keep the buffered response empty and omit Content-Length. The response cancellation token
is driven by the common request deadline and client-drop boundary. Producer reads and sends select
the cancellation branch first, so a slow client can retain at most two prefetched chunks and the
producer closes the anonymous file without requiring another downstream poll.

## Consequences

WCS no longer retains a vector of raster chunks or a complete encoded TIFF in heap memory, and an
oversized TIFF fails before an HTTP success response is returned. The raster sample grid remains a
bounded full-coverage buffer because arbitrary chunk order and GeoTIFF image encoding require a
complete ordered sample plane. This is bounded file-backed response streaming, not a claim of
constant-memory raster reprojection or scanline-native datastore ordering.

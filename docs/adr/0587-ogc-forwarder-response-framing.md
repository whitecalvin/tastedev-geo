# ADR 0587: Preserve response framing through the authenticated OGC forwarder

Date: 2026-09-21

Status: Accepted locally; official WMTS and WCS remain HOLD.

## Context

Attempt 54 revalidated the immutable five-suite prefix and ran WMTS 1.0 once against the unchanged
source-bound candidate. WMTS reported 62 total, 55 passed, two direct failures, five inherited
failures and zero skips. The triggering ImageMosaic `GetTile` request ended at TEAM Engine with a
connection reset.

An offline regression executed the exact ImageMosaic layer, style, matrix, row and column against the
preserved combined data directory. Rendering completed in less than five seconds and returned a
decodable 256 by 256 PNG whose byte count and digest matched the attempt-local cache entry. The
renderer was therefore not stalled.

The authenticated forwarding boundary removed upstream `Content-Length` as though it were a
hop-by-hop header, but did not set either `HttpListenerResponse.ContentLength64` or chunked transfer
encoding. The 262,488-byte PNG was consequently exposed as a close-delimited response. TEAM Engine
observed the connection close as a reset even though the candidate had completed and cached the
tile.

## Decision

- Treat `Content-Length` as an end-to-end response framing field, not a hop-by-hop header.
- When the upstream response declares a bounded content length, set `ContentLength64` before copying
  the body and require the copied byte count to match it exactly.
- When the upstream response length is unknown, use chunked transfer encoding explicitly.
- Bound forwarded response bodies independently from request bodies; the default limit is 64 MiB
  and the accepted configuration range is 1 through 256 MiB.
- Preserve Attempt 54 as failed, non-resumable evidence. Do not relabel or rerun it.

## Verification

- The exact preserved ImageMosaic request passes the ignored offline Rust regression and decodes as
  a 256 by 256 PNG.
- The forwarder self-test copies and compares a deterministic 262,488-byte response.
- A real loopback upstream and the real forwarder process preserve HTTP status, `Content-Length` and
  every response byte for that same body size.
- OGC console policy, exact-v0.1.3 orchestration contracts, PowerShell parsing and Rust formatting
  pass.
- No candidate build or official suite ran during remediation.

## Consequences

The locally reproduced connection-reset cause is closed without changing application runtime source
or the candidate binary. Official conformance remains HOLD. A separately authorized zero-state
continuation may revalidate the immutable five-suite prefix, execute WMTS once, and only after WMTS
passes execute the still-unrun WCS once. It must not rebuild the candidate or repeat the first five
suites.

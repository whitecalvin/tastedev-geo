# ADR 0078: WMS BLANK exception image

## Status

Accepted.

## Decision

- `EXCEPTIONS=BLANK` and `application/vnd.ogc.se_blank` return a bounded image only when WIDTH,
  HEIGHT, FORMAT, and BGCOLOR form a valid image request. Otherwise the existing XML exception is
  returned, matching reference fallback behavior.
- PNG and JPEG are supported. The output is an opaque single-color canvas using BGCOLOR (white by
  default), including when the failed map requested transparency.
- Width and height are positive and capped at 4,096, total pixels at 16,777,216, and encoded bytes
  at the server response limit before allocation or publication.
- WMS 1.3 advertises BLANK after the complete generation path is active. Bounded INIMAGE rendering
  is specified separately by ADR 0237.

## Evidence and limits

- Unit tests decode the generated PNG, verify exact RGBA pixels, and reject an oversized request.
- HTTP integration verifies error dispatch returns an image rather than XML.
- A committed 32x24 reference fixture and fresh candidate capture compare at zero changed pixels,
  zero mean absolute error, and SSIM 1.0 across all 768 pixels.

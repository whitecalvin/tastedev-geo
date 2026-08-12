# ADR 0237: Bounded WMS INIMAGE exception contract

## Status

Accepted for the code-only core profile; live image differential remains pending.

## Decision

- WMS 1.1.1 advertises, in order, `application/vnd.ogc.se_xml`,
  `application/vnd.ogc.se_inimage`, `application/vnd.ogc.se_blank`, and `application/json`.
  WMS 1.3.0 advertises `XML`, `INIMAGE`, `BLANK`, and `JSON`, matching the pinned GeoServer
  transformer contracts.
- `EXCEPTIONS=INIMAGE` and `application/vnd.ogc.se_inimage` are accepted case-insensitively only
  when WIDTH, HEIGHT, FORMAT, and BGCOLOR form a valid bounded PNG or JPEG request. Invalid or
  oversized image contexts retain the existing WMS XML exception response.
- The image uses the requested background, white by default, and opaque black text. Text contains
  only the public exception code, optional locator, and already non-disclosing public message.
  It is capped at 2,048 characters, control characters are normalized, unsupported glyphs become
  `?`, and the deterministic embedded 8x8 font avoids host-font and native-library dependence.
- Width and height remain capped at 4,096, pixels at 16,777,216, and encoded bytes at the response
  ceiling. Rendering writes only inside the validated RGBA allocation and performs at most the
  visible bounded glyph work.

## Evidence and limits

- WMS unit tests verify both version-specific capability sequences, byte-identical repeated PNG
  output, exact dimensions, visible black and white pixels, opaque alpha, oversized dimension
  rejection, and encoded output-limit rejection.
- Server HTTP regression verifies WMS 1.3 `INIMAGE` PNG, the WMS 1.1.1 MIME alias with JPEG, and XML
  fallback for an unsupported image format.
- The pinned Java source and its WMS exception tests establish the advertisement, alias, media, and
  fallback contract. A live reference/candidate INIMAGE pixel comparison is still unavailable and
  therefore the aggregate exception compatibility remains partial.

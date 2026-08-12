# ADR 0197: GeoPackage binary envelope integrity

## Status

Accepted as partial core-profile compatibility.

## Context

The GeoPackage reader previously used the binary header envelope indicator only to
skip a fixed byte count. Non-finite, reversed, dimensionally unsupported, or incorrect
envelopes could therefore accompany a valid WKB body without detection. The empty bit
was also checked only for one header combination, not against the decoded geometry.

## Decision

- Parse binary envelope values using the header byte order and reject truncated,
  non-finite, or reversed ordinate ranges.
- Reject XYM and XYZM envelope indicators because M-bearing geometry is outside the
  current lossless core model. Reject an XYZ envelope on a 2D WKB body.
- Compare any declared XY envelope with the decoded geometry envelope using a fixed
  relative tolerance of `1e-12` before predicate evaluation or publication.
- Require the header empty bit and the decoded geometry's actual empty state to agree
  in both directions. Empty geometries must not carry an envelope.
- Keep header SRS, geometry type, Z requirement, and bounded WKB validation as
  independent checks so one valid field cannot mask another corrupt field.

## Consequences

Malformed header ranges and row-level envelope drift now terminate streaming with a
stable non-disclosing backend error. Tests cover little-endian parsing, finite/order
checks, envelope mismatch, empty-bit symmetry, and a real store-query rejection, while
the existing catalog-to-WFS and RTree paths remain green. Full M support and
deployment-owned container compatibility remain outside the verified profile.

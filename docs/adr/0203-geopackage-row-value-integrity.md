# ADR 0203: GeoPackage row value integrity

## Status

Accepted as partial core-profile compatibility.

## Context

Decoded SQLite values were converted to Rust variants without enforcing descriptor
nullability, finite floating-point values, temporal lexical validity, or a scalar byte
ceiling before copying text and blobs. Corrupt rows could therefore fail late in OGC
serialization or consume unbounded per-value memory.

## Decision

- Reject TEXT or BLOB values larger than 8 MiB before allocating an owned copy.
- After decoding, reject null values for non-null descriptors and non-finite floats.
- Require DATE values to use the shared ISO calendar-date parser. Require GeoPackage
  DATETIME storage to use the exact UTC millisecond form defined in ADR 0209, followed
  by shared calendar/time validation.
- Apply these checks before predicate evaluation and feature publication; expose only a
  stable non-disclosing backend error for corrupt source data.
- Keep geometry byte, coordinate, topology, type, dimension, envelope, and SRS checks
  as independent validation layers.

## Consequences

Malformed temporal and numeric values cannot leak into WFS/WMS serializers, and one
scalar cannot trigger an unbounded copy. Tests cover oversized text/blob, non-null and
finite-value guards, invalid and non-core DATETIME rows, a non-finite SQLite row, and the existing
catalog-to-WFS vertical. Deployment-specific scalar ceilings and broader per-response
memory accounting remain pending.

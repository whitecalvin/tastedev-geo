# ADR 0494: WFS error boundaries use exact live OGC semantics

## Status

Accepted on 2026-08-27; standalone runner and clean digest-bound parity verified.

## Decision

Restore the original six DIFF-005 requests for unknown Describe/GetFeature types, zero count,
negative start index, unsupported output format, and malformed Unicode CQL. Execute them against the
authenticated live reference and one isolated candidate. Require exact status, base media type, and
the existing OGC exception comparator's code, locator, and message category. Keep the raw malformed
query fixed in source and all response bodies bounded and temporary.

## Verification and consequences

The decision self-test rejects one changed dimension. Live diagnostic execution passes all 18
status/media/body dimensions across six requests. Clean source/digest-bound replay also passed from
revision `b81d7926a0ecb9a00f02e0969e1dde02072a63af` with candidate digest admission enabled.
DIFF-005 is individually verified; the aggregate matrix remains HOLD for separately tracked cases.

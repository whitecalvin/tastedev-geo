# ADR 0495: WFS stored-query lock rejection is compared as a bounded live contract

## Status

Accepted on 2026-08-27; standalone runner and clean digest-bound parity verified.

## Decision

Restore DIFF-009 as two authenticated administrator requests: one KVP GET and one XML POST. Both
use the standard `GetFeatureById` stored query with `GetFeatureWithLock`. Require each reference and
candidate response to be HTTP 400 with an `ExceptionReport`, `InvalidParameterValue`, locator
`STOREDQUERY_ID`, and no lock identifier. Also require exact base media type and semantic OGC
exception parity.

Obtain one bounded fixture feature identifier through the reference reader identity. Start the
candidate with a uniquely named probe-owned PostGIS lock schema, create only the three required lock
tables and indexes, and drop that exact validated schema during cleanup. Pass database credentials
only through the child process environment. Parse XML with DTD processing prohibited and a one-MiB
document limit; never persist bodies or connection material.

## Verification and consequences

The decision self-test rejects a changed locator and a changed comparison dimension. Source closure
requires the two case markers and expected exception identity. Live diagnostic execution passes all
reference expectations, candidate expectations, media comparisons, and semantic body comparisons
for both requests. Clean source/digest-bound replay also passed from revision
`f43bedc2a7731666a3a3a315a5f9b04f575da889` with candidate digest admission enabled. DIFF-009 is
individually verified; the aggregate matrix remains HOLD for the separately tracked cases.

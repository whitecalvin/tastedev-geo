# ADR 0438: Core capabilities structural differential

## Status

Accepted.

## Context

The authenticated reader/administrator differential proved status, base media type, and access
decisions for WMS and WFS `GetCapabilities`, but it did not judge the returned capabilities body.
Using the general XML comparator would make the core profile depend on every optional GeoServer
operation and vendor metadata item. Ignoring the body entirely would allow a candidate to negotiate
the wrong version, omit a required operation, publish a different catalog, or over-advertise an
operation that the reference does not expose.

## Decision

`compat-tests` provides a dedicated `capabilities` comparison kind. It recognizes bounded WMS,
WFS, WMTS, and WCS capabilities roots and requires all of the following:

- the same service and negotiated response version;
- every operation required by the TasteGeo core profile;
- no candidate operation that is absent from the reference document; and
- the exact set of published resource identifiers.

The reference may advertise additional optional or write operations. This is an explicit subset
rule for the first core profile, not a general XML tolerance. Provider prose, endpoint authorities,
schema locations, and vendor-specific metadata are outside this structural decision and remain
covered by service contracts, security checks, or later profile work.

The authenticated role runner applies this comparison to eight successful documents: WMS, WFS,
WMTS, and WCS for both reader and administrator identities. It requires exactly eight structural
decisions before emitting its existing aggregate PASS marker. Status and base media type remain
exact independent checks. ADR 0439 records the core-service scope expansion.

## Consequences

The differential gate can no longer pass solely because both sides authorize the request. Missing
core operations, wrong version negotiation, catalog drift, and unsupported over-advertisement fail
closed with bounded diagnostics. A new clean immutable-source live run is still required before the
result can become signed release evidence; stored captures and unit tests are development evidence
only.

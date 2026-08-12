# ADR 0093: WFS GML HTTP streaming

## Status

Accepted for the bounded WFS 2.0 GML core profile. Public namespace/CRS parity and its live
differential were subsequently completed by ADR 0094.

## Context

GeoJSON and CSV emitted one feature per HTTP body frame, but GML buffered every feature because
its collection counts precede members. The bounded match-count pass introduced for exact GeoJSON
metadata makes those leading counts available without retaining result features.

## Decision

- Non-hits GML uses the same bounded/cancellable match-count preflight as GeoJSON.
- The GML prefix contains exact `numberMatched` and page-aware `numberReturned`; each validated
  feature is encoded and emitted as one `wfs:member` chunk, followed by one closing chunk.
- Every prefix/member/suffix chunk is charged against the cumulative output byte limit before it
  is yielded. Backend, validation, cancellation, or limit errors terminate fail-closed without
  emitting a partial failing member.
- The server routes GML through the observed streaming body path, so EOF, late error, and client
  drop retain the common once-only metrics/audit/cancellation behavior.

## Evidence

WFS tests cover prefix + two member chunks + suffix with exact counts. Server HTTP tests cover an
XML POST producing prefix + member + suffix frames and the GML media type. WFS/server unit,
document, and all-target/all-feature clippy checks pass.

## Consequences

The three core WFS output formats no longer retain a page of features at the HTTP layer. The count
preflight intentionally performs a second bounded query. ADR 0095 adds successful
filtered/projected fixtures and ADR 0096 adds WFS 1.0/1.1 encodings. Backend-native count
optimization and broader versioned conformance fixtures remain pending.

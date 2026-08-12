# ADR 0097: Versioned WFS hits contract

## Status

Accepted for WFS 1.0, 1.1, and 2.0 core-profile hits requests.

## Context

The prior hits serializer always returned a minimal WFS 2.0-shaped document. GeoServer uses three
observable contracts: WFS 2.0 returns `next`, `numberMatched`, `numberReturned=0`, timestamp, and
schema location; WFS 1.1 returns the actual `numberOfFeatures`; WFS 1.0 preserves its compatibility
behavior of `numberOfFeatures=0`. All three use `text/xml` for hits.

## Decision

- Hits serialization receives the full GetFeature plan and selects the same version profile as
  feature serialization.
- The server binds a WFS 2.0 continuation link to its externally visible service endpoint after
  request and catalog validation. Query parameters are encoded, not interpolated as raw input.
- Differential XML comparison normalizes only the deployment authority and leading base path of a
  pagination link. The endpoint name and sorted decoded query key/value pairs remain exact, so an
  operation, type, version, or result-type change still fails.
- Timestamp and schema-location value normalization retains the existing attribute-presence gate.

## Evidence

Comparator tests prove authority/query-order normalization and reject changed operations. WFS,
server, and comparator unit tests plus all-target/all-feature clippy pass. The same `sf:roads`
success suite now includes WFS 1.0, 1.1, and 2.0 hits and passes all 11 status, media-type, and
semantic-body comparisons.

## Consequences

Hits responses no longer claim the wrong protocol version, and WFS 2.0 pagination metadata is
present without coupling the protocol crate to an HTTP request type. Backend-native count remains
an optimization opportunity; the bounded cancellation-aware count pass remains authoritative.

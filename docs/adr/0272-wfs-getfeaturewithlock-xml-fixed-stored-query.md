# ADR 0272: GetFeatureWithLock XML fixed stored query

## Status

Accepted for the fixed WFS 2.0 `GetFeatureById` query; live differential remains on hold.

## Decision

The XML `GetFeatureWithLock` profile accepts exactly one `StoredQuery` using the current or
deprecated standard `GetFeatureById` identifier and exactly one bounded `Parameter` named `ID`.
The pre-authorization envelope extracts only those two bounded identity values and resolves the
qualified feature identifier to a canonical catalog layer before a write grant is evaluated.

After authorization, the strict XML tree parser independently validates the same shape, lowers the
ID through the shared ResourceId planner, and reuses atomic acquisition, snapshot revalidation,
owner binding, output ceilings, and cleanup. Query/StoredQuery mixtures, custom identifiers,
missing/repeated parameters, and non-ID parameters fail before lease acquisition.

The Rust response remains a GML 3.2 `FeatureCollection` carrying `lockId`. The reference GML32
encoder's generic GetFeatureById branch emits a bare feature and does not visibly preserve a lock
identifier. Returning an unrecoverable lease is not adopted without live differential evidence.

## Consequences

- A type-less XML stored query cannot fall back to service-wide authorization.
- Unit evidence covers bounded envelope extraction, exact planning, and malformed variants.
- Authenticated HTTP evidence uses a layer-specific write grant and verifies one returned feature,
  one usable owner token, and explicit cleanup.
- Exact reference response-shape parity remains an unapproved known difference pending a reachable
  reference server.


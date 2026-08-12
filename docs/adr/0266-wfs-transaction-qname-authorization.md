# ADR 0266: WFS Transaction type identity before write authorization

## Status

Accepted for the bounded WFS 2.0 transaction core profile; live reference and distributed database
evidence remain on hold.

## Decision

The mutation envelope records bounded namespace declarations and only the type identity needed for
authorization: each `Update`/`Delete` `typeName` attribute and each direct feature element under
`Insert`. It does not interpret property values, geometry, or filters before authorization.

Every collected QName is resolved by namespace URI and local name to a canonical published catalog
identity. The common dispatcher requires write authorization for every canonical layer. The
authorized transaction parser preserves each element's bounded raw QName alongside its local name
and reuses the same namespace-aware resolver for Insert, Update, and Delete before constructing the
atomic datastore plan.

KVP `XMLNS` cannot become trusted XML metadata. Unknown, ambiguous, conflicting, or spoofed namespace
bindings fail with a bounded `TYPENAMES` exception and the supplied URI is not reflected.

## Consequences

- Alternate XML prefixes work with canonical layer grants across Insert, Update, and Delete.
- Multi-operation and multi-layer transactions require conjunctive authorization before value or
  filter interpretation.
- Retaining raw element names prevents Insert from losing its namespace identity during tree parsing.
- Unit evidence covers all three mutation forms; authenticated HTTP evidence covers a canonical
  specific-layer grant, spoof rejection, KVP namespace forgery rejection, and committed Update.
- Live multi-relation PostGIS, reference differential, external-writer coordination, and distributed
  recovery evidence remain pending.

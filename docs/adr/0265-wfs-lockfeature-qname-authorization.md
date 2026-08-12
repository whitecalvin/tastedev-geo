# ADR 0265: WFS LockFeature QName identity before write authorization

## Status

Accepted for query-bearing `LockFeature` in the bounded core profile; live and token-refresh
resource evidence remain on hold.

## Decision

Query-bearing `LockFeature` uses the bounded mutation envelope to expose only trusted XML namespace
metadata and direct `Query` type names before authorization. Every type QName is resolved by
namespace URI and local name to its canonical published catalog identity. The common dispatcher
requires the authenticated principal's write grant for every resolved layer before semantic filter
parsing, datastore reads, or lease acquisition.

The authorized parser receives the same trusted request context and repeats the canonical catalog
binding when constructing datastore queries. KVP `XMLNS` values cannot become trusted namespace
metadata. Unknown, ambiguous, conflicting, or spoofed bindings return a bounded `TYPENAMES` error
without reflecting the supplied URI.

## Consequences

- Alternate XML prefixes cannot create policy aliases and work with canonical layer grants.
- Multi-query lock requests preserve conjunctive authorization across every canonical layer.
- Authenticated HTTP evidence covers successful acquisition/release plus spoofed XML and forged KVP
  namespace rejection before lease acquisition.
- Token-only refresh has no query type identity in the request; its owner-bound resource lookup and
  resource-specific pre-authorization are defined by ADR 0267.
- Live reference, shared persistent multi-process, and restart evidence remain pending.

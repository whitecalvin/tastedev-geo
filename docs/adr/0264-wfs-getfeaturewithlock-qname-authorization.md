# ADR 0264: WFS GetFeatureWithLock QName identity before write authorization

## Status

Accepted for the bounded core profile; live reference and distributed lock evidence remain on hold.

## Decision

The bounded WFS mutation envelope extracts only root metadata, namespace declarations, and direct
`Query` type names before authorization. It does not interpret filters, feature values, or execute a
datastore query. The extracted context is marked as trusted XML transport metadata and is subject to
the same node, depth, attribute, namespace, and query-count ceilings as the authorized parser.

For `GetFeatureWithLock`, every query type QName is resolved by namespace URI and local name to its
canonical published catalog identity before write authorization. The authorized semantic parser and
lock planner reuse that context and canonical identity. A canonical-looking prefix bound to a
different URI, an unknown or ambiguous local name, and a client KVP `XMLNS` forgery fail before lock
acquisition. Error responses remain bounded and do not reflect the supplied namespace URI.

## Consequences

- Alternate XML prefixes require only the canonical layer write grant and cannot create policy aliases.
- Multi-query authorization remains conjunctive over all canonical resources.
- Pre-authorization parsing is deliberately envelope-only; semantic query processing still occurs
  after authentication and authorization.
- Authenticated HTTP evidence covers a canonical write grant, successful token acquisition and
  release, spoofed XML namespace rejection, and forged KVP namespace rejection.
- `LockFeature` and `Transaction` resource extraction require their own operation-specific evidence;
  this decision does not mark those boundaries complete.

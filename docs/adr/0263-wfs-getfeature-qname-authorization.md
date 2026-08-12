# ADR 0263: WFS GetFeature QName identity at the authorization boundary

## Status

Accepted for the bounded core profile; live reference differential evidence remains on hold.

## Decision

The shared request context carries a trusted `RequestEncoding` assigned by the protocol adapter.
Clients cannot select this value through KVP parameters. WFS and WCS XML adapters mark contexts as
XML only after bounded parsing; ordinary query parsing remains KVP.

For WFS `GetFeature`, every single, nested query-set, and native join type name is resolved to its
canonical public catalog name before authorization. A qualified XML type name is resolved by its
captured namespace URI and local name, including when the supplied prefix text equals the catalog's
usual prefix. An undeclared KVP type continues to require the published qualified name or an
unambiguous local name. A client-supplied KVP parameter named `XMLNS` is never treated as trusted XML
namespace metadata.

The common dispatcher authorizes the complete ordered canonical resource set conjunctively. The WFS
planner then binds the same canonical names and published namespace URIs before schema or datastore
work. Unknown, ambiguous, conflicting, or spoofed bindings fail with a bounded `TYPENAMES` exception
and do not reflect the supplied URI.

## Consequences

- Equivalent XML prefixes do not create distinct policy identities or require duplicate grants.
- A canonical-looking prefix bound to the wrong URI is rejected instead of bypassing URI validation.
- Query-local declarations are bounded and flattened only when non-conflicting; incompatible scoped
  reuse fails closed rather than guessing namespace scope.
- KVP-specific namespace extension syntax beyond the declared core profile remains unsupported.
- Unit and authenticated HTTP evidence covers single, multi-query, join, spoofed canonical prefixes,
  and forged KVP `XMLNS`; live GeoServer parity remains pending.

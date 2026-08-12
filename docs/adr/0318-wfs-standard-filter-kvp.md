# ADR 0318: WFS standard FILTER KVP

## Status

Accepted for bounded WFS GetFeature KVP requests.

## Context

XML POST queries were translated into the private `FILTER_XML` adapter parameter, and native join
requests already accepted the standard `FILTER` parameter. Ordinary single and grouped GetFeature
KVP requests, however, did not route public `FILTER` values to the shared FES parser. This made the
public KVP surface inconsistent with both the XML and join paths.

## Decision

- Accept one standard URL-decoded `FILTER` value for a single GetFeature query and parse it through
  the same bounded XML filter parser used by XML POST.
- For WFS 2.0 query sets, accept repeated or parenthesized `FILTER` values and align them with the
  existing bounded one-type query groups. Convert each value to the private adapter parameter only
  after grouping so downstream planning has one filter path.
- Split parenthesized filters only at the byte position after each parsed XML root and its closing
  protocol parenthesis. Never interpret `)(` inside element text or attributes as a query boundary.
- Treat public `FILTER`, private `FILTER_XML`, and `CQL_FILTER` as mutually exclusive. Also reject a
  public filter when feature/resource identifiers or the fixed stored query select the request.
- Keep `FILTER_XML` private for ambiguity-free XML POST adaptation; it is not an alternative public
  protocol spelling.

## Verification

WFS tests cover a standard single filter, two aligned parenthesized filters including a literal that
contains `)(`, a truncated group, and conflicts with CQL or the private adapter value. An
authenticated HTTP test sends a URL-encoded FES 2.0 During filter
through the GET boundary and verifies the same strict temporal selection as XML POST: one inside
row is returned while outside and exact-boundary rows are excluded.

## Consequences

Single and grouped GetFeature KVP requests now expose the standard FES XML parameter without
duplicating parsing or lowering. Parenthesized grouping retains the existing 32-query and 64 KiB
ceilings. Live GeoServer differential evidence and broader FES temporal relations remain pending.

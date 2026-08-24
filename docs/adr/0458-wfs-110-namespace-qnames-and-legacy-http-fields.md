# ADR 0458: WFS 1.1 namespace QNames and legacy HTTP fields

## Status

Accepted for the WFS core read profile.

## Context

Preserved official WFS 1.1 runs exposed three late interoperability boundaries. WFS 1.1 uses the
singular `NAMESPACE=xmlns(prefix=uri)` KVP form, permits `featureVersion="ALL"` on non-versioned
queries, and sends filter property QNames through a request-local namespace alias. The legacy TEAM
Engine HTTP parser also looked up `Content-Type` with case-sensitive XPath even though HTTP field
names are case-insensitive.

## Decision

- Parse singular WFS 1.1 `NAMESPACE` separately from the WFS 2.0 plural `NAMESPACES` grammar and
  reject ambiguous use of both.
- Accept only the bounded passive `featureVersion="ALL"` profile for the current non-versioned
  feature store.
- Resolve type, projection, sort, and filter property QNames through the declared request namespace,
  then lower only the canonical catalog-local property name. Unknown and spoofed bindings fail
  closed before datastore execution.
- Emit HTTP/1 response field names in title case. Their semantics remain case-insensitive, while the
  spelling supports legacy OGC tooling.

## Verification

WFS and server regressions cover schema defaults, namespace aliases, QName filters, raw HTTP title
case, graceful shutdown, and disconnected clients. Focused warnings-as-errors and the official
TEAM Engine WFS 1.1 run r5 pass. The r5 result is 99 total, 99 passed, zero leaf failures, and zero
inherited failures.

## Consequences

WFS 1.1 now has a zero-error local official checkpoint. It remains diagnostic rather than release
eligible until the report and runner are bound to the same immutable signed candidate as every
other required suite.

# ADR 0108: REST CSRF and CORS boundary

## Status

Accepted for the non-browser core administration profile.

## Decision

Unsafe methods (`POST`, `PUT`, `PATCH`, and `DELETE`) below `/rest` and `/admin` fail with 403 when
the request contains any `Origin` header or when `Sec-Fetch-Site` is `cross-site` or `same-site`.
Malformed or duplicate fetch-site metadata also fails closed. No access-control allow-origin header
is emitted. Requests without browser provenance metadata continue to the existing authentication
and default-deny authorization boundary. OWS endpoints are not affected.

## Consequences

Browsers cannot use automatically attached Basic credentials to drive catalog or reload writes
from another origin. The core profile intentionally provides no browser administration UI, so even
same-origin writes carrying `Origin` are rejected. Adding a UI requires a separate reviewed exact
origin and anti-CSRF-token profile; this decision must not be weakened to reflected or wildcard
credentialed CORS.

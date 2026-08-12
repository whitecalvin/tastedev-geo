# ADR 0109: Single-pass REST authentication

## Status

Accepted.

## Context

REST handlers first authenticated and authorized a request, then repeated authentication inside the
shared denial renderer to distinguish 401 from 403. For local Basic credentials this counted one
failed HTTP request twice and repeated expensive Argon2 verification.

## Decision

REST authorization returns either a principal or a non-secret denial value. The denial value is
`Unauthenticated` with an optional already-known anonymous principal, or `Forbidden` with the
already-authenticated principal. Every handler passes that value directly to the common denial
renderer. The renderer emits the correct 401/403 response and audit action without invoking the
authenticator again.

## Consequences

Authentication and lockout accounting occur exactly once per REST request. Existing unauthenticated
and forbidden response semantics remain intact, and denial audits now preserve the attempted read
or write action. A live HTTP regression proves that four failures do not trigger a five-failure
lock, while the fifth failure does.

# ADR 0183: bounded REST audit resources

## Status

Accepted for the core profile.

## Context

REST authorization evaluates a distinct secured collection for every controller, but
the shared audit helper previously emitted the fixed resource
`REST/*/workspaces`. That made successful and denied events for other controllers
incorrect and prevented reliable collection-level security review. Recording raw
workspace identifiers instead would allow user-controlled, unbounded audit
cardinality.

## Decision

- Carry the exact `SecuredResource` that was authorized or denied together with the
  authenticated principal.
- Require successful handlers to retain that authorization context until the audit
  event is emitted; helpers may not reduce it to a principal alone.
- Derive the audit resource from the fixed controller collection as
  `REST/*/{collection}`.
- Deliberately omit workspace identifiers and other request values from the audit
  resource. Subject, action, outcome, and bounded reason remain separate fields.
- Apply the same resource derivation to authenticated, unauthenticated, allowed, and
  forbidden results.

## Consequences

REST audit events now identify the controller collection that made the authorization
decision while preserving bounded cardinality and avoiding workspace disclosure.
Regression coverage fixes both allowed and denied resources and proves that a
workspace-scoped secured resource still records only its fixed collection.


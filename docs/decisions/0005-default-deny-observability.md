# ADR 0005: Default-deny request authorization and bounded observability

- Status: accepted
- Date: 2026-08-07

## Context

OGC requests cross authentication, resource authorization, proxy metadata, logging, metrics, and audit trust boundaries. Credential material and arbitrary request fields must not flow into long-lived request extensions or telemetry.

## Decision

- OGC endpoints use default-deny authorization. Liveness, readiness, and metrics remain independently routable for deployment controls.
- Authentication is an adapter contract returning only a principal identifier and roles. The adapter must not retain or return credential material, and failures expose a stable non-disclosing error.
- Grants match role, action, service, workspace, and layer. Missing scopes are wildcards, but no wildcard crosses a service boundary. Transaction and lock operations require write permission.
- Secrets are resolved from validated environment references into a redacted wrapper and zeroized when dropped. Missing and invalid references never include names or values in errors.
- Client addresses use the direct socket peer unless the peer belongs to an explicitly trusted proxy network. Malformed forwarding metadata from a trusted proxy is rejected.
- Request and audit telemetry use fixed schemas. They cannot contain request bodies, query strings, authorization headers, cookies, or connection strings.
- Metric dimensions are enums with bounded cardinality. Request IDs, subjects, workspaces, and layers are not metric labels.

## Consequences

- A newly constructed server rejects valid OGC requests until an authenticator and explicit grants are installed.
- Authentication mechanisms such as OIDC or mutual TLS remain replaceable adapters; this ADR does not select one credential protocol.
- Audit resources contain catalog identifiers and may be operationally sensitive, so access to the audit sink remains privileged.
- The metrics endpoint reports aggregate counters only and carries no request-derived labels.

## Verification

- `cargo test -p tastegeo-security -p tastegeo-observability -p tastegeo-server`
- `cargo clippy -p tastegeo-security -p tastegeo-observability -p tastegeo-server --all-targets --all-features -- -D warnings`

Tests cover anonymous and unmatched denial, resource and action isolation, service-boundary wildcards, secret redaction, bounded metric labels, HTTP allow/deny behavior, trusted proxy address resolution, audit emission, and credential/query non-disclosure.

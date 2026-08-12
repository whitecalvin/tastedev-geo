# ADR 0188: authenticator-backed role metadata

## Status

Accepted as partial core-profile compatibility.

## Context

The pinned `RolesRestController` lists roles and roles assigned to a user, and also
supports role/group association mutations. GeoServer-RS authenticators already held
the authoritative role assignments used for authorization, but exposed only the
credential verification method. A separate fixed REST response could drift from
production bearer or local Basic configuration, while exposing credential storage
would violate the secret boundary.

## Decision

- Extend the authenticator contract with read-only, non-secret `role_names` and
  `roles_for_subject` metadata methods. Defaults disclose nothing.
- Derive bearer metadata only from bounded principals and local Basic metadata only
  from `LocalUserStore` role sets. Never return tokens, password hashes, lockout state,
  or credential references.
- Bound bearer subject, role, credential-count, and text cardinality at construction.
- Add administrator-only `/rest/security/roles[.json|.xml]` and
  `/rest/security/roles/user/{user}` GET routes. Extensionless output defaults to the
  reference XML shape; JSON is explicitly negotiable.
- Require the distinct `REST/roles` `Administer` action and grant it only to production
  administrators. User lookup is length/control/path bounded and unknown users return
  a non-reflecting 404.
- Do not implement role/group mutations until a validated durable security store can
  atomically persist and roll back changes.

## Consequences

Role inspection now reports the same assignments that authenticate and authorize the
running process without crossing the credential boundary. Role association CRUD,
groups, named role services, durable security configuration, and authenticated
reference differential evidence remain pending, so `REST-DISC-045` and aggregate REST
support remain partial.


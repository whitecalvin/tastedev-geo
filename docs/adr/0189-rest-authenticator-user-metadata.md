# ADR 0189: authenticator-backed user metadata

## Status

Accepted as partial core-profile compatibility.

## Context

The pinned `UsersRestController` lists enabled users and also supports user/group
mutations and named user services. GeoServer-RS authenticators already hold the
subjects that can authenticate, but their credential representations must never be
exposed through REST, logs, fixtures, or evidence. A separately maintained fixed
user list could also diverge from the principals accepted by the running server.

## Decision

- Extend the authenticator contract with a read-only, non-secret `subject_names`
  metadata method whose default discloses nothing.
- Derive bearer subjects only from validated bounded principals and local Basic
  subjects only from `LocalUserStore` keys. Do not access or serialize tokens,
  password hashes, lockout state, or credential references.
- Add administrator-only `/rest/security/usergroup/users[.json|.xml]` GET routes.
  Extensionless output defaults to the reference XML shape; JSON is explicitly
  negotiable.
- Report each configured authenticator subject as enabled because these entries are
  the active principals accepted by that authenticator. Keep output sorted and
  bounded by authenticator construction limits.
- Require the distinct `REST/users` `Administer` action and grant it only to
  production administrators.
- Do not implement user/group mutation, password policy, named user services, or
  persistence until a validated durable security store can atomically persist and
  roll back those changes.

## Consequences

User inspection now reflects the running authenticator's active subjects without
crossing the credential boundary. User CRUD, password policy, groups, named user
services, durable security configuration, and authenticated reference differential
evidence remain pending, so `REST-DISC-050` and aggregate REST support remain
partial.

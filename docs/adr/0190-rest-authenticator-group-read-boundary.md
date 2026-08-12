# ADR 0190: authenticator group read boundary

## Status

Accepted as partial core-profile compatibility.

## Context

The pinned `UsersRestController` lists groups, groups assigned to a user, and users
assigned to a group. GeoServer-RS currently authenticates bearer or local Basic
subjects with authorization roles, but has no independent user-group store. Treating
roles as groups would invent a relationship that the runtime does not enforce.

## Decision

- Add read-only authenticator metadata methods for group names, groups for a subject,
  and subjects for a group. Defaults expose no groups, preserve known-subject
  identity, and never infer groups from roles.
- Add administrator-only group list, per-user group list, and per-group user list GET
  routes under `/rest/security/usergroup` with the reference sorted XML/JSON shapes.
- Require the distinct `REST/groups` `Administer` action. Unknown subjects or groups
  return a non-reflecting 404, and identifiers use the existing bounded lookup rules.
- For the current bearer and local Basic authenticators, report an empty group list
  because neither runtime has a configured group source. A known user therefore has
  zero groups; an unknown group is not accepted as an empty existing group.
- Do not implement association or group mutation until a validated durable security
  store can atomically persist and roll back changes.

## Consequences

The REST API exposes the current runtime's actual group capability without leaking
credentials or conflating authorization roles with groups. Non-empty groups,
associations, named services, group CRUD, persistence, and authenticated reference
differential evidence remain pending, so `REST-DISC-050` stays partial.

# ADR 0181: production administrator REST grant parity

## Status

Accepted.

## Context

REST controller tests use explicit per-resource grants. The production bearer and local
Basic security bootstrap retained an older fixed controller list, so newly implemented
authenticated routes would correctly return 403 even to an administrator. This was an
integration gap rather than a handler or authentication failure.

## Decision

- Generate administrator REST grants through one shared function used by both bearer
  and local Basic bootstrap paths.
- Preserve read/write grants for existing mutable catalog and service-settings
  collections.
- Grant read only to About/status, CRS, fonts, index, resource, global/workspace
  settings, and template read profiles.
- Grant write only to the compatible reload and reset lifecycle endpoints.
- Grant `Administer` only to the fixed catalog-mode inspection endpoint.
- Keep the established workspace-wildcard semantics of a collection grant with no
  workspace constraint; do not add anonymous or reader REST access.
- Verify all new resources against an authenticated administrator and assert that the
  inverse action remains denied for read-only, write-only, and administer-only collections.

## Consequences

Production security configurations can reach every implemented REST route without
grant drift, while read-only surfaces do not receive unused mutation authority.
User-managed fine-grained policies, distributed identity providers, and authenticated
reference differential evidence remain separate release-gate work.

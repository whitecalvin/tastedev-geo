# ADR 0401: Cost-bounded hosted CI and release evidence isolation

Status: Accepted

## Context

The single hosted workflow ran workspace tests, supply-chain tooling, a network-isolated OCI build,
and release-only evidence jobs from overlapping branch-push, pull-request, main-push, scheduled, and
manual events. A pull request followed by a merge and an exact-main release dispatch therefore paid
for the same expensive prerequisites several times. Release evidence still requires GitHub-hosted
OIDC identity, a clean exact-main checkout, the restricted OCI rehearsal, signed SBOM and runtime
subjects, hosted fuzz, and independent hosted nodes; local tests cannot replace those observations.

## Decision

- Run automatic CI only for pull requests targeting `main` and pushes to `main`.
- Automatic pull-request and main-push runs execute only the bounded fast workspace test job.
- Cancel an obsolete in-progress run only when a newer event belongs to the same pull request.
- Run pinned dependency audits in a read-only weekly job with no OIDC permission. Generate and sign
  the SBOM only in an explicitly dispatched release run.
- Run the network-isolated build, restricted OCI rehearsal, OIDC signatures, component reports, and
  hosted distributed-node evidence only on explicit `workflow_dispatch`.
- Keep hosted fuzz on the weekly schedule and explicit release dispatch. Scheduled fuzz does not mint
  release signatures; only the exact-main manual run can do so.
- Bound the fast, supply-chain, and network jobs with explicit timeouts.
- Enforce this event/job separation with `tools/test-ci-cost-policy.ps1` and the automated
  `SUPPLY-012` security-matrix case.

## Consequences

Normal feature development retains an independent hosted fmt/Clippy/unit/doc/OGC check without
rebuilding and resigning the release artifact on every commit. Dependency and fuzz drift is still
detected weekly, while a release candidate receives the complete hosted evidence set exactly when
authorized. A successful fast CI run is not OCI, provenance, fuzz, distributed, or release evidence.
Direct feature-branch pushes without a pull request intentionally do not allocate a hosted runner;
developers use the documented local gate before opening or updating a pull request.

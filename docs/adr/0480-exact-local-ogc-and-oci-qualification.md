# ADR 0480: Preserve exact local OGC and restricted OCI qualification as unsigned evidence

## Status

Accepted. Hosted signatures and production components remain required.

## Context

Standalone service diagnostics could not prove that every official suite used
one source, binary and environment. Earlier failed candidate-set directories
also could not be resumed or combined. A fresh exact-source aggregate was
therefore required after the embedded schema and WFS 2.0 repairs.

The same source also needed a current local check of the production container
controls before spending hosted CI capacity. Local OCI evidence cannot replace
an independently retained hosted artifact or attestation.

## Decision

- Bind one clean source commit to one bounded regular release binary and one
  non-materializing environment identity.
- Require the complete live differential matrix and reference-backed PostGIS
  parity before official suite execution.
- Execute the seven pinned suites once in a new empty directory and require the
  fixed combined-profile total, pass and official-skip cardinalities with zero
  direct or inherited failures.
- Independently rehash every execution manifest, EARL report and CTL summary
  after publication.
- Run the same exact source through a vendored, locked, offline network-none
  OCI build and verify non-root, read-only, network-disabled runtime controls,
  health and graceful shutdown.
- Keep both manifests `release_eligible=false`. Promotion requires a hosted OCI
  digest, a verified runner execution signature and signed component evidence.

## Verification

- Environment identity records four reference, two PostGIS and four runner
  observations without materializing endpoint or secret values.
- The full differential matrix passes 17/17 with pending zero, including
  distinct role identity and backend cancellation/recovery observations.
- Reference-backed PostGIS status, media type and matched count are exact.
- The ordered seven-suite runner passes all seven fixed profiles with zero
  direct or inherited failures.
- Independent verification rehashes 21 bound files across the seven suites.
- The exact-source local OCI gate passes network-none locked/offline build,
  fixed non-root identity, read-only root, disabled network, dropped
  capabilities, no-new-privileges, health and graceful termination.

## Consequences

The current implementation has strong local evidence for the OGC and OCI
behavior needed by the hosted release path. It is not cryptographic release
evidence. Source publication, exact-main hosted build/signing, production
distributed and independent FFI observations, rollout/recovery, the
operator-manual endurance run and immutable final bundle remain release gates.

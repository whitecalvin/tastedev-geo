# ADR 0502: Rebaseline exact-main hosted release evidence

## Context

Exact-main `ea329f1045ccfdb33e5d70805f09533dcaf28877` completed one manual hosted release run. All nine
executable jobs passed and the schedule-only job was skipped by design. Twelve retained artifacts
were downloaded once into a new isolated local area. Pinned Cosign 3.0.6 and the repository
verifiers independently accepted the eight detached bundles, hosted network build, runtime archive,
hosted fuzz campaign, two distributed precursor nodes and aggregate, both hosted component reports,
and corresponding-source archive.

The hosted observations resolve the hosted build/provenance gate and the external hosted fuzz case,
but they do not contain production edge, identity-provider, shared-state, failure-domain, partition,
automatic rollback, migration/recovery, or independent semantic native/FFI observations.

## Decision

Promote only the hosted build and signed-artifact readiness row to `PASS`. Record OCI and distributed
runtime as `PARTIAL` because their hosted precursors pass while their production controls remain
unobserved. Keep security, rollout/recovery, nine-component, endurance, and final acceptance gates
on HOLD. Treat the checked-in security matrix as the static baseline: its hosted-fuzz case can be
resolved by exact-source external evidence without rewriting the baseline case definition.

Prepare a seven-file production handoff outside the source tree with all forms bound to the same
source and candidate image. The package must remain HOLD-safe until an authorized observer replaces
each placeholder with an actual measurement and its typed gate emits a PASS-only report.

## Consequences

The readiness documents now distinguish completed hosted evidence from missing production and
independent evidence. A local rehearsal, hosted two-node precursor, or invented observation cannot
close `DIST-001`, `FFI-001`, production OCI, rollout, migration/recovery, or OGC CITE. The common
acceptance binding, final freeze, revision 4 restart, immutable final bundle, and final report remain
prohibited until their prerequisite reports and independently verified component signatures exist.

# ADR 0447: Bind differential environment identities to observed evidence

- Status: accepted
- Date: 2026-08-23

## Context

The differential component writer required opaque reference-environment, PostGIS-fixture, and
runner-environment digests supplied directly on its command line. Their shape was validated, but
there was no evidence showing how they were derived. Any three syntactically valid invented values
could therefore label an otherwise valid live run.

## Decision

Generate one create-new, source-bound environment identity manifest before a live release
qualification. The producer performs four bounded authenticated OGC capabilities probes, two
bounded PostGIS fixture schema/hits probes, and at least four runner/toolchain observations. It
hashes the bounded observations and emits only aggregate digests, cardinalities, the source
revision, and explicit false flags for secret and endpoint materialization.

Replace the three free-form digest parameters in the differential component writer with the
manifest path. Strict intake requires the exact property set, source revision, digest shapes,
cardinalities, false disclosure flags, unique keys, a bounded regular file, and byte stability
throughout the live run. The complete accepted manifest is materialized in both the same-identity
and PostGIS fixed-check artifacts and compared back to the immutable input before publication.

## Consequences

Reference, fixture, and runner identities are now reproducible observations rather than labels
invented at assembly time, without persisting endpoints or authentication data. Any manifest drift,
duplicate key, wrong source, forbidden disclosure flag, or incomplete probe set fails before PASS
evidence is published. The identity manifest and synthetic self-tests do not replace the actual live
qualification, component signature, or independent cryptographic verification.

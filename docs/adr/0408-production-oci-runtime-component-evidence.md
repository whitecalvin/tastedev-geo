# ADR 0408: Production OCI runtime evidence and component assembly

- Status: accepted
- Date: 2026-08-22

## Context

The hosted archive proves an immutable exact-source image and an isolated empty-data runtime, while
local production-mount rehearsals deliberately state `release_evidence=false`. The fixed OCI
component therefore lacked production data/cache/state observations.

## Decision

Add a three-state (`preserved`, `violated`, `not_observed`) production OCI contract bound to exact
source, final image, runtime archive, deployment environment, and data/cache/state manifests. It
requires at least two instances, bounded safe reads and authorized writes, immutable/non-root/
read-only/network-isolated hardening, data integrity, writable and restart-stable cache/state,
health, and bounded graceful termination. Violations FAIL and missing observations HOLD.

The component producer independently revalidates the bounded hosted OCI archive/evidence tree,
rehashes the archive, reruns the typed production gate, rechecks all snapshots and clean source, and
emits the six fixed component checks. PASS-only output is create-new.

## Consequences

The template and synthetic component self-test remain HOLD-safe and are not production evidence.
Actual production observations plus component signing and independent verification are required.

# ADR 0462: Isolated WFS 1.0 CITE standard fixture

## Status

Accepted for WFS 1.0 qualification preparation.

## Context

The configured reference publishes none of the ten `cdf` and `cgf` feature types required by the
official WFS 1.0 suite. The pinned GeoServer source contains the authoritative fixture, but its SQL
drops and recreates fourteen tables. Applying it to the shared PostGIS database or overlaying the
active reference data directory would risk unrelated data and invalidate existing evidence.

## Decision

- The pinned source fixture is validated in place for bounded regular files, ten exact public/native
  feature-type identities, required safe XML, datastore parameter shape, fourteen SQL table identities
  and an explicit destructive-SQL marker.
- Live readiness is a separate authenticated, bounded and DTD-disabled WFS 1.0 Capabilities check.
  It reports only fixture cardinality and missing public names; URLs and authorization values are not
  materialized.
- Deployment uses the source-provided WFS 1.0 Compose profile under a unique project name with a
  disposable database, GeoServer and data directory. The shared reference and PostGIS deployment are
  never modified by this preparation path.
- A live missing count above zero is HOLD and prohibits the seven-suite candidate-set run.

## Verification

The failure-first policy test initially failed because the validator was absent. The validator
self-test accepts an exact generated ten-type fixture and rejects a removed schema. The pinned source
passes with 102 bounded files, ten required types and fourteen required SQL table identities; the live
reference correctly remains HOLD with zero present and ten missing types. PowerShell parsing reports
zero errors.

## Consequences

The WFS 1.0 prerequisite now has a reproducible, non-destructive deployment path. An operator must
still start the isolated environment and produce a live 10/10 PASS before the aggregate CITE run. The
current official WFS 1.0 and overall release gates remain HOLD.

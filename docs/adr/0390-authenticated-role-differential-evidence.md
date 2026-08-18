# ADR 0390: Distinct authenticated role differential evidence

## Status

Accepted and verified on 2026-08-19.

## Context

DIFF-015 could not be evaluated while the reference reader and administrator Authorization values
identified the same account. After a distinct least-privilege reference reader was provisioned,
the first six-case live comparison found matching authorization decisions but a media-type drift:
the reference authenticated REST denial used GeoServer's HTML error media type while the candidate
returned plain text.

## Decision

- Provision a dedicated reference reader without changing the existing administrator, then verify
  WMS/WFS read access and REST management denial before updating local environment configuration.
- Keep all four credentials in named environment settings only and scan captured textual evidence
  to ensure none of their values is persisted.
- Return authenticated REST 403 denials with `text/html; charset=iso-8859-1`, matching the reference
  contract already used by anonymous REST authorization failures.
- Treat DIFF-015 as automated-live only when the distinct reader and administrator comparison
  reports all six status and base Content-Type cases as passing.

## Consequences

DIFF-015 now has live PASS evidence for reader WMS/WFS 200 and REST 403 plus administrator WMS/WFS
and REST 200. This does not satisfy backend cancellation/timeout parity, known-difference approval,
production identity-provider controls, endurance, or final release acceptance.

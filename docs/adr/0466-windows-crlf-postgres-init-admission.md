# ADR 0466: Windows CRLF PostgreSQL init admission

## Status

Accepted after the first authorized isolated Apply attempt.

## Context

The zero-state and image preflight passed, and the isolated launcher was invoked exactly once under
operator approval. GeoServer reached healthy, but PostgreSQL exited with code 126 before the approved
two-service running-set check. Docker event evidence and the mounted source showed that
`01-init-user.sh` contained sixteen CRLF line endings. The Windows bind mount therefore did not meet
the Linux entrypoint execution contract.

## Decision

- The failed attempt is final evidence and is never resumed or automatically retried.
- Failure cleanup removes the attempt's containers and network but preserves its two isolated volumes
  until a separate destructive-cleanup approval.
- Compose preflight now admits the mounted init script only when it is a bounded regular file with a
  shebang, no UTF-8 BOM, no NUL, and no carriage-return byte.
- The self-test creates valid LF and invalid CRLF scripts and requires the latter to fail. The existing
  `SUPPLY-050` security case covers this strengthened policy.
- The checked-out fixture script is normalized to BOM-free LF for a future zero-state attempt. This
  does not authorize volume deletion or another Apply invocation.

## Verification

The preserved execution record reports one Apply attempt and a nonzero result. Post-cleanup inspection
finds zero project containers, zero project networks, and two retained project volumes. Docker events
show PostgreSQL exit 126 and GeoServer healthy before cleanup. The normalized script has zero carriage
returns, and the strengthened preflight policy self-test passes.

## Consequences

Actual live 10/10 readiness was not reached and the OGC gate remains HOLD. Before another attempt, an
operator must separately authorize deletion of exactly the two retained isolated volumes and one new
zero-state Apply. Shared GeoServer, PostGIS, data directory, GitHub workflows, and revision 4 remain
untouched.

# ADR 0468: Docker engine restart during isolated WFS 1.0 Apply

## Status

Accepted

## Context

The failed-volume cleanup was explicitly approved once. It removed exactly two verified unused
isolated volumes, after which the zero-state Compose preflight passed. The corrected isolated WFS 1.0
launcher was then explicitly approved and invoked once under separate create-new attempt evidence.

Both approved service containers were created and started. During the bounded Compose wait, Docker
Desktop transitioned through stopping, stopped and starting states. Compose consequently returned a
nonzero result. The launcher's bounded cleanup removed project containers and network while retaining
the two newly created diagnostic volumes. No live-readiness request was made.

## Decision

- Classify this attempt as `docker-engine-restarted-during-apply`, not as a fixture, GeoServer, or
  launcher contract failure.
- Preserve the attempt, result, diagnostic record and the two isolated volumes.
- Do not splice this attempt into a later run and do not retry it automatically.
- Require a new explicit approval before a future exact cleanup and launcher Apply.
- Require a fresh zero-state preflight after cleanup and only then permit the next Apply.
- Preserve only a fixed bounded launcher failure class in future operator logs; never emit or persist
  raw Compose output merely to improve diagnosis.
- Keep the shared GeoServer, PostGIS, data directory, GitHub workflows and revision 4 outside this
  isolated recovery path.

## Consequences

Actual WFS 1.0 fixture readiness remains HOLD at this checkpoint. A later successful deployment must
still pass the source-attributed live gate with exactly ten required types present and zero missing;
this infrastructure failure provides no CITE or release evidence.

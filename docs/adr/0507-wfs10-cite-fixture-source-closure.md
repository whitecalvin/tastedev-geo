# ADR 0507: Restore the WFS 1.0 CITE fixture validation boundary

## Status

Accepted.

## Context

The isolated WFS 1.0 CITE preflight and live-readiness runners referenced a standard-fixture
validator that was absent from the repository and from reachable history. Consequently, the
read-only zero-state preflight could not close its source contract even though the fixture source
was present. The aggregate security matrix also did not require the referenced validator, so the
missing source was not detected by its repository-tool inventory.

## Decision

Provide a fail-closed validator with exactly three explicit modes: source-only validation, bounded
live-reference validation, and self-test. Source validation requires a non-linked 102-file fixture,
safe bounded XML, the exact fourteen source feature types, all ten release-applicable feature types,
two PostGIS datastore shapes, and the exact fourteen-table destructive SQL identity. Live validation
accepts only a bounded HTTP(S) reference and reports the ten-type readiness cardinality without
persisting endpoint or authorization material. The Compose preflight policy executes the validator
self-test, and the aggregate security matrix requires the validator source.

## Consequences

The read-only attempt preflight now fails before any container state change when the authoritative
fixture is missing, linked, malformed, unsafe, incomplete, or identity-different. It passes against
the current source at 102 files, ten applicable types and fourteen SQL tables, and attempt 4 remains
zero-state. Starting the isolated environment is still a separate state-changing action requiring
explicit approval; this decision neither runs CITE nor promotes OGC release readiness.

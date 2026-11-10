# ADR 0513: WFS 2.0 feature versions retain real snapshots and state transitions

## Status

Accepted on 2026-08-28 for local implementation and verification. Fresh official CITE execution
remains a pending gate.

## Context

The WFS 2.0 CITE feature-version group becomes applicable only when both
`ImplementsFeatureVersioning` and `ImplementsVersionNav` are true. Advertising those constraints
without retaining old feature content would make `previousRid`, member state and successor queries
non-executable.

## Decision

- Amendment 2026-11-05: ordinary WFS handlers do not implicitly create an in-memory
  history manager. A reused physical key retains its live public FID. Enable the history
  extension explicitly with `with_version_manager`, or configure the durable history path
  in the server. Capability claims follow that explicit selection. Existing history files
  and explicitly configured version navigation remain supported and are never discarded.
- Attach a bounded version manager only to transactional WFS handlers and derive both capability
  claims from its presence.
- Retain complete immutable feature snapshots, their datastore physical identity, public version
  identifier, predecessor, numeric version and lifecycle state.
- Insert creates version 1 in `valid` state with no predecessor. Update and Replace move the prior
  snapshot to `superseded` and create a new `valid` version with `previousRid`. Delete keeps the last
  snapshot and moves it to `retired`.
- Implement exact, FIRST, LAST, PREVIOUS, NEXT and ALL lookup on the same history chain. A missing
  NEXT result is a successful zero-match feature collection. An ordinary exact ResourceId absent
  from history continues through the datastore read path.
- Parse WFS Replace as one feature plus one ResourceId filter, perform delete and insert in the same
  datastore transaction, and include ReplaceResults in the committed response.
- Preserve the existing authorization, owner-bound lock, bounded stream, cancellation, rollback and
  output-limit boundaries. History is updated only after datastore commit.
- When `GEOSERVER_RS_FEATURE_HISTORY_PATH` is configured, load a bounded versioned JSON document
  before handler publication and atomically replace it through a synchronized same-directory file.
  The file must be outside the read-only source data directory. The same manager is retained across
  data-dir reload, REST catalog rebuild and durable-state recovery.

## Verification

- WFS unit tests cover immutable history, version numbering, predecessor links, state transitions,
  exact/PREVIOUS/NEXT/LAST lookup, bounded selector parsing, transaction result XML and Replace XML.
- A server HTTP test executes the four active CITE meanings: first version has no predecessor,
  updated predecessor is superseded, replacement has no NEXT successor, and deleted content is
  returned as retired.
- A reopen test proves complete snapshots, states and predecessor links survive manager recreation;
  truncated or oversized persistence input fails closed.
- The complete WFS and server suites and all-feature warnings-as-errors checks pass.
- An attempt-local optimized Windows candidate passed a live authenticated PostGIS update, emitted
  `previousRid`, atomically materialized a non-empty history chain, restarted with the same history
  document, and resolved NEXT to the valid successor without changing the history during that read.
  The executable and native source snapshot remained bound to their recorded digests.
- The first authenticated official WFS 2.0 observation ran against a fresh isolated database,
  history and lock schema after the runner boundary was corrected. It produced 183 total results:
  114 passed, 34 failed and 35 skipped. Feature-version execution failed and history remained
  unchanged, so this ADR's local tests are not promoted to CITE or release PASS.

## Consequences

The feature-version CITE branch is now connected to an executable transactional fixture rather than
a capability-only declaration. In-memory mode remains available through explicit manager injection;
release fixtures requiring restart survival must configure the durable path. A newly built native
candidate and fresh official suite cardinalities must be verified before release evidence or
historical skip totals are changed.

The authenticated runner now places no credential in the target URL, report or fixture and records
the binary/history/PostGIS binding. The failed first cardinality is preserved only as observation;
the checked-in applicability policy is unchanged. Subsequent work must fix the recorded transaction,
locking, stored-query and feature-version failures and requires a separately authorized fresh suite.

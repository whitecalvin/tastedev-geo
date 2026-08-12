# ADR 0129: Durable-state corruption rehearsal uses a copied primary/backup pair

## Context

The durable REST state store had unit coverage for last-known-good fallback, but the operations gate
requires a process-level restore and corruption rehearsal. The configured source data directory and
any operator-owned state must remain untouched.

## Decision

Create two authenticated workspace mutations in a candidate-owned temporary state file so atomic
saves produce a current primary and a prior validated backup. Stop the owned process, copy both
opaque files to a second temporary directory outside the source data directory, and start a new
candidate from that restored pair. Require readiness and both catalog resources.

Then damage only the copied primary. Require the next process to recover the backup, reach readiness,
preserve the older catalog boundary, and repair the primary. Finally damage both copied documents
and require startup to exit before readiness. Generate reader/admin bearer credentials only in
memory and child environments. Serialize only outcome booleans and recovery time, with
`release_evidence: false`, and remove both temporary directories.

## Consequences

The local single-writer runtime proves isolated primary/backup restore, validated LKG fallback, and
fail-closed double corruption across real process starts. It does not prove access-controlled backup
storage, checksums across hosts, concurrent administrative drain, database backup, filesystem or
volume failure, container/orchestrator recovery, image/state pairing, production retention, or an
approved recovery SLO.

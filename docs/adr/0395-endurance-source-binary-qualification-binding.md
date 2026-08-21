# ADR 0395: Bind endurance evidence to source, binary, and qualification bytes

## Status

Accepted

## Context

The revision 4 qualification manifest bound the source commit, candidate binary,
patched reference dependency, and five qualification artifacts. The endurance
checkpoint recorded workload, readiness, memory, and error evidence but did not
repeat that binding. A completed summary could therefore not prove by itself that
the qualified binary and evidence remained unchanged throughout the run.

## Decision

Every 86,400-second run resolves the newest qualification directory before memory
preflight or evidence cleanup and fails if that manifest is missing or invalid. It
requires the exact source HEAD, candidate binary digest, ImageN patch contract,
zero-error request counts, and all five artifact byte digests.

Each checkpoint persists a path-free `source_binding` containing the manifest,
source, candidate, patch, and artifact-count identities. Before every atomic
checkpoint, the runner rehashes the manifest, candidate binary, and qualification
artifacts. Resume requires the exact same binding and rejects older unbound release
checkpoints. Short instrumentation remains explicitly unbound and cannot claim
release evidence.

## Consequences

A final summary now directly establishes source/binary/qualification continuity,
while deployed-reference JAR identity remains an independent pre-start check. An
invalid newest qualification cannot silently fall back to older evidence. The task
action needs no host path argument, avoiding path leakage and operator drift.

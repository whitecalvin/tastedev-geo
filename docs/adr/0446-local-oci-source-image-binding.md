# ADR 0446: Bind local OCI diagnostics to an exact source and image

- Status: accepted
- Date: 2026-08-23

## Context

The local restricted-runtime gate produced a saved archive and correctly marked it release
ineligible, but its evidence identified only a generic `local-current-worktree` profile. It did not
record or require a clean source revision, nor did it retain the Docker image ID. The archive hash
alone could not bind a production handoff or later comparison to the source and runtime image that
were actually exercised.

## Decision

Require an explicit 40-character expected source commit and a completely clean Git worktree before
vendoring or container work begins. Reject any HEAD mismatch. After the runtime-only build, resolve
and validate the immutable `sha256:` Docker image ID. Emit schema-2 evidence with the exact source
revision, candidate image digest, prefixed runtime archive digest, and the existing restricted-build
and runtime observations. Retain `release_eligible=false`.

Extend the static container policy test to require all three bindings so removing them fails before
an expensive Docker rehearsal. Suppress the Docker build process stdout and stderr at the call site;
the gate exposes only its bounded result markers and machine-readable evidence, so registry metadata
and implementation-specific build diagnostics do not enter operator logs.

## Consequences

A passing local rehearsal can seed a source/image-consistent HOLD handoff and can be compared with a
future hosted artifact without claiming hosted provenance or release eligibility. Dirty or ambiguous
worktree executions fail before creating the output tree. Hosted build, attestation, registry
identity, signing, and independent verification remain mandatory release evidence.

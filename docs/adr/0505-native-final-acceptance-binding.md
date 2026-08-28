# ADR 0505: Give the native profile its own final acceptance binding

## Status

Accepted.

## Context

The existing final acceptance bundle uses a container image digest as its universal candidate
identity. Reusing that field for a Windows executable would be ambiguous and could splice evidence
from the deferred container profile into the native first release.

## Decision

Add `native-final-acceptance-gate` with a separate schema. It binds one exact source revision to the
Windows target, candidate executable, package manifest, configuration, `Cargo.lock`, CycloneDX SBOM,
dependency inventory, independent signature result, immutable bundle, and the nine ordered gates
that precede final acceptance in `native-windows-v1`.

Missing signatures, zero placeholder digests, or HOLD gates produce HOLD. Any failed gate or nonzero
blocker/high count produces FAIL. PASS requires all nine gates with nonzero evidence digests and a
nonzero immutable bundle. Inputs with a container target, unknown/missing/duplicate/reordered gates,
unknown fields, or malformed identities are rejected. Only PASS may create a synced report, and an
existing output is never overwritten.

## Consequences

Historical container acceptance remains byte-compatible and valid only for its original profile.
The native template is intentionally HOLD-safe until revision 4 and every earlier native gate are
complete. The evaluator does not generate or endorse evidence; it only prevents cross-profile and
cross-candidate assembly.

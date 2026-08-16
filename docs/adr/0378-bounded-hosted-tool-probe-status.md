# ADR 0378: Hosted build traces retain bounded tool-probe outcomes

## Context

The network-isolated Cargo build completed successfully, but trace summarization rejected the run
when a wrapped auxiliary build tool returned a nonzero status during capability probing. Build
scripts may intentionally test unsupported compiler or linker options and continue with a supported
alternative. Requiring every observed invocation to succeed made the evidence gate depend on those
legitimate probes even though the enclosing locked, offline Cargo build had already succeeded.

## Decision

Accept every recorded process status from 0 through 255 and retain it in the normalized trace that
is hashed into hosted evidence. Reject missing, negative, oversized, or malformed values. Continue
to require the enclosing locked, offline Cargo build to return zero before trace summarization runs.
The policy self-test pins the bounded status check.

The binary-provenance policy is also aligned with the quota-safe workflow contract: artifact
preservation and keyless attestation occur only for an explicit `workflow_dispatch`, rather than
ordinary pushes. This retains a deliberate evidence publication boundary without weakening the
job-scoped identity-token and attestation permissions.

## Consequences

Expected capability probes no longer invalidate an otherwise successful hosted build, while their
outcomes remain integrity-bound and cannot be silently removed or rewritten. A failing Cargo build,
an unrecorded tool, malformed trace record, unbounded generated output, or any other trace contract
violation still fails closed.

The root-owned build container writes the summary as mode `0444`. The hosted runner can therefore
read and verify it after the container exits, while neither the owner nor the runner receives a
write bit. Mode `0400` was unusable because the container root and hosted runner are different
identities.

An unexpected ELF dependency fails with only its bounded shared-library basename. This is already
the semantic value intended for the evidence allowlist; paths, arguments, environment values, and
binary content remain undisclosed. The diagnostic makes a fail-closed allowlist drift actionable
without broadening it speculatively.

The observed release executable also declares the standard glibc x86_64 interpreter
`ld-linux-x86-64.so.2` in its dynamic dependency inventory. The runtime rehearsal already proved
that exact executable starts and becomes healthy in the pinned Debian image. The workflow and
independent evidence verifier therefore include that single loader basename in their exact
allowlists; unrelated shared libraries remain rejected.

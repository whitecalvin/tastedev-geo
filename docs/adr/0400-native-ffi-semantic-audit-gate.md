# ADR 0400: Native and FFI semantic audit evidence is fail-closed

## Status

Accepted.

Schema 1's generic inventory binding is superseded by ADR 0411 and schema 2.

## Context

The automated unsafe/FFI inventory detects dependency, build-script, native-source and workspace
unsafe-boundary drift. `FFI-001` still requires an independent semantic review of native dependency
source, invoked build tools, shipped binary linkage, and decoder/database FFI behavior. The release
component policy names `native-ffi-audit`, but a generic artifact digest could not distinguish a
complete independent audit from an incomplete or self-authored statement.

## Decision

Add `native-ffi-audit-gate`. Its schema binds an approved policy and external evidence to the exact
source revision, candidate image, `Cargo.lock`, and unsafe/FFI inventory digests. The evidence must
identify the auditor, builder, audit statement, auditor signature, signature verifier, trust root,
and per-scope observations only by SHA-256 digest. The approved policy fixes the auditor and trust
root, while evidence records `verified`, `not_verified`, or `failed`; names, endpoints, credentials,
paths, and report contents are neither required nor emitted.

The fixed scopes are native dependency source, build scripts and tools, binary linkage, and
decoder/database FFI. Each scope records bounded reviewed-item and finding counters plus an
observation digest. Duplicate or malformed scopes, impossible counters, and policy binding drift are
invalid. Missing or unreviewed scope coverage and a not-yet-verified signature are `HOLD`. Builder
self-review, failed signature verification, unresolved high/critical findings, or unresolved
low/medium findings above the approved policy ceiling are `FAIL`. Only complete independently
verified evidence is `PASS`.

The report repeats the builder/auditor identities and every bounded scope observation so changing an
input observation cannot produce the same signed component input. The CLI reads at most 1 MiB and
writes an output only for `PASS`, with create-new and durability sync. `HOLD` and `FAIL` return
distinct nonzero exits and cannot leave a report that could be mistaken for release evidence.

## Consequences

- `FFI-001` cannot be closed by the automated inventory or by a generic unsigned assertion.
- An external auditor must still create and sign the underlying statement and observations. The gate
  validates their bindings and decision semantics; it does not perform or impersonate the audit.
- A passing report can be supplied as the `native-ffi-audit` check of the `security-assurance`
  component, then signed and independently verified under the fixed component policy.
- Until real external input passes, `FFI-001`, `security-assurance`, and final acceptance remain
  `HOLD`.

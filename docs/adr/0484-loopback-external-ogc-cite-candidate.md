# ADR 0484: Allow a loopback-owned external OGC CITE candidate

## Status

Accepted as an execution-path prerequisite. It is not release evidence and does not attest an OCI image.

## Context

The official CITE console runner could either test the configured reference service or start one
owned host binary. The retained exact-main OCI archive is independently verified, but a container
started from that archive cannot be tested as `target=candidate`: using the reference mode would
mislabel the execution, while substituting the host binary does not exercise the release image.

An external candidate address is security-sensitive. Accepting a hostname, remote address, TLS
endpoint, user information, path, query, or fragment would expand the runner into an SSRF-capable
general network client and would make sanitization and ownership ambiguous.

## Decision

`run-ogc-cite-console.ps1` accepts an optional `CandidateBaseUri` only when `Target` is `candidate`.
Candidate execution requires exactly one of `CandidateBinary` and `CandidateBaseUri`.

The external base URI must be an absolute plain-HTTP URI whose host parses directly as a loopback IP
address. Its path must be `/`, and user information, query, and fragment are forbidden. Hostnames,
including `localhost`, are rejected to avoid resolution drift. The canonical authority is used for
the readiness probe and suite target and is covered by the existing output sanitizer.

Every published or failure manifest records `candidate_execution_mode` as `owned-binary`,
`external-loopback`, or `reference`. External mode does not start, stop, or otherwise claim ownership
of the process behind the endpoint. The caller remains responsible for lifecycle and immutable image
identity verification.

## Verification

The failure-first console policy rejected the change because `CandidateBaseUri` and the external-mode
self-test did not exist. The self-test now accepts one numeric loopback endpoint and rejects HTTPS,
hostname, non-loopback, user-information, path, query, and fragment variants. The complete console
execution policy and candidate-set policy pass.

## Consequences

This closes only the console transport prerequisite. A separate OCI-owned orchestrator must verify
the retained archive, exact image ID, restricted container configuration, published loopback port,
readiness, lifecycle cleanup, and source/image binding before an external execution can contribute to
release evidence. Local external execution remains `release_eligible=false`, and runner/component
signatures are still required.

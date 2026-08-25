# ADR 0487: Differential identity input fails closed before reference observation

## Context

The release preflight searched process, user, machine, and bounded environment-file inputs, while
the differential identity producer searched only process scope and an unbounded file. A preflight
could therefore PASS an operator configuration that the producer could not consume. Duplicate names,
linked files, and oversized files were also not rejected by the producer itself, so bypassing the
runbook preflight weakened the live evidence boundary.

## Decision

Make the producer read a regular, non-linked environment file no larger than one MiB and reject
duplicate assignments by name. Search process, user, and machine settings before the accepted file,
matching the preflight's lookup scopes. Reject malformed or multiline target versions and reader
authorization, and reject reference base URLs containing embedded user information, a query, or a
fragment. Complete this intake only after exact clean-source and create-new output checks and before
making any reference request.

Extend the producer self-test with a synthetic bounded file, duplicate-name rejection, and an output
disclosure assertion. Strengthen `tools/test-differential-environment-identity-policy.ps1`, run it
directly in the bounded pull-request fast job, and bind the canonical inventory and compatibility
matrix to the producer.

## Consequences

Preflight and identity production now agree on where operator inputs may exist, and direct producer
invocation retains the core file-safety boundary. This does not establish that any current live input
exists, that the reference or PostGIS fixture is reachable, or that the same-identity differential
passes. Those release gates remain HOLD until external observations are generated from an exact clean
source revision.

# ADR 0386: Component evidence uses a fixed, byte-bound release contract

## Status

Accepted.

## Context

The immutable final bundle and Sigstore verifier already bound a component report to a source,
candidate image, signature, verifier, policy, and trust root. The report itself was previously
accepted from any JSON document carrying `schema_version = 1`, `decision = pass`, and matching
source/image identities. That allowed a syntactically valid but incomplete report to reach the
signature step without proving the mandatory checks for its component.

The component aggregation step must also bind the bytes that support each required check. It must
not infer missing checks, accept caller-selected policy reductions, or persist HOLD/FAIL as a
release component report.

## Decision

Add a fixed schema-1 component evidence policy and `component-evidence-gate`.

The compiled contract and `docs/release-component-policy.json` define the same exact nine core
components and their required check IDs. The gate:

- rejects an unknown policy revision, component, check, missing check, extra check, duplicate ID,
  or reused evidence digest;
- requires the source revision, candidate image, and policy digest to use canonical identities;
- resolves every check to one portable relative regular file beneath a non-symlink artifact root;
- hashes the actual bounded bytes and requires an exact file-and-directory inventory with no
  symlink, special entry, alias, empty directory, or unreferenced artifact;
- repeats the complete inventory and digest pass after evaluation to detect mutation;
- makes FAIL dominate HOLD and HOLD dominate PASS; and
- creates a new report only for PASS, leaving HOLD/FAIL on standard output with a nonzero exit.

The Sigstore component verifier independently snapshots and validates the checked-in policy, requires
the report policy digest to match those exact bytes, and requires the exact report fields, fixed
policy revision, exact required check set, distinct check digests, and matching source/image/component
before invoking cryptographic verification. A component-specific report such as the production
distributed gate output is first included as one required check artifact; it is not signed directly
as a final component report.

## Consequences

An arbitrary or weakened JSON document can no longer become component PASS merely by matching the
source and image identities. Every final component has one deterministic minimum check set and
binds the bytes for every check before signing.

The gate validates aggregation and byte integrity, not the truth of external observations. Actual
hosted, OCI, distributed, differential, endurance, recovery, and conformance evidence remains HOLD
until the corresponding component-specific producers have emitted independently verifiable PASS
artifacts.

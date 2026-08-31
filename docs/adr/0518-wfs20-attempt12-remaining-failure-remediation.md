# ADR 0518: Attempt 12 remaining WFS failure remediation is source-verified only

## Status

Accepted as local source and regression-test evidence. Attempt 13 has not been built or executed,
so official WFS 2.0 zero-error conformance remains unconfirmed.

## Context

The preserved attempt 12 observation completed 183 assertions with 136 pass, 22 fail, zero
inherited failure and 25 skip. The 22 failures grouped into spatial filter (10), transactional WFS
(2), locking WFS (6) and feature versions (4). Request/response correlation against the preserved
EARL report and sanitized runner log reduced them to three shared boundary defects rather than 22
independent implementations.

First, WFS 2.0 BBOX envelopes using EPSG:4326 authority axis order were passed to the datastore as
latitude/longitude instead of the internal x/y order. BBOX applied to a declared scalar property
also escaped the parameter boundary as a generic processing error.

Second, the official lock cleanup uses an empty WFS 2.0 `Transaction` carrying an owner-bound
`lockId` and `releaseAction="ALL"`. The transaction parser and authorization preflight required at
least one mutation type, so cleanup failed before the lease backend and later locking assertions
cascaded.

Third, Update and Replace return immutable version resource identifiers. The suite follows those
identifiers with the standard GetFeatureById stored query, while version-history routing previously
recognized only an explicit ResourceId filter. The stored query therefore fell through to the
physical datastore where the immutable version identifier does not exist.

## Decision

- Decode WFS 2.0 spatial-filter envelopes through the negotiated CRS axis policy before datastore
  lowering. Resolve a nonempty BBOX ValueReference against the published schema and reject a
  non-geometry/non-geography operand as `InvalidParameterValue` at the `FILTER` boundary.
- Accept a zero-operation WFS 2.0 Transaction only when it has one safe lock identifier. Require
  `releaseAction="ALL"`, authorize the request from the owner-bound token resource set, and release
  that token through the bounded lease backend without opening a datastore transaction. Missing,
  expired or foreign tokens remain fail closed.
- Route the fixed GetFeatureById stored query through durable feature history before physical
  datastore execution. Exact version identifiers return their immutable snapshot; an unknown exact
  identifier retains the normal datastore/not-found behavior.
- Cover the three paths at both WFS-library and HTTP-service boundaries. Preserve attempt 12 and do
  not create a candidate, fixture or official execution for attempt 13 without a new approval.

## Verification

The following source gates pass on 2026-08-30:

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- `cargo test --workspace --all-features`
- workspace documentation tests included by the workspace test command
- `git diff --check`

The WFS library reports 92 passing tests. The server suite reports 166 passing tests and five
explicitly ignored external-fixture tests. New regressions cover WFS 2.0 BBOX axis/scalar behavior,
empty owner-bound Transaction cleanup, HTTP authorization of that cleanup and version RID lookup
through the standard stored query.

## Consequences

The observed attempt 12 root causes are closed in source and local regression tests, but the 22
official failures are not reclassified or marked passed. Attempt 12 remains immutable failed
diagnostic evidence and `release_eligible=false`. Attempt 13 still requires a separately approved,
exactly-once optimized candidate build, fresh zero-state fixture and one official WFS 2.0 suite
execution. GitHub workflows, signing and revision 4 remain outside this decision.

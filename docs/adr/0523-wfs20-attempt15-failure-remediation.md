# ADR 0523: WFS 2.0 attempt 15 remaining-failure remediation

## Status

Accepted for source remediation. Official conformance remains unverified until a separately
approved zero-state attempt 16 is executed exactly once.

## Context

The preserved attempt 15 WFS 2.0 result was 183 total, 144 pass, 14 fail and 25 skip. The 14
failures were distributed across four bounded groups:

- eight spatial-filter assertions;
- two `Replace` assertions;
- two `GetFeatureWithLock` assertions; and
- two feature-version assertions.

Attempt 15, its database volume, container, fixture, logs and official result remain preserved.
This remediation must not create a candidate or fixture for attempt 16 and must not execute an
official suite.

## Decision

### Spatial-filter literal order

FES/GML geometry literals are preserved in their declared coordinate order. WFS response axis
ordering applies to response serialization, not to incoming filter coordinates. Applying the
response-axis policy to BBOX literals inverted the exact CITE extents and caused empty results for
the secondary geometry property.

### Replace identifiers

`gml:identifier` is parsed separately from an application-schema property whose local name is
`identifier`. The application property is sent to the datastore unchanged. The GML identifier is
attached only to the immutable history snapshot and emitted as `gml:identifier` when that version
is serialized. The private history key is never sent to the datastore, and a schema collision with
that reserved key fails closed.

### GetFeatureWithLock projection

The lock snapshot now uses the public schema projection when the request does not specify a
projection. This excludes internal datastore primary-key columns while retaining the feature ID
used for leasing. Snapshot validation, lease acquisition, re-read and exact feature-set comparison
remain unchanged.

### Feature-version harness boundary

The remaining two failures occur before an HTTP request. ETS 1.43 calls `Document.adoptNode` while
assembling a versioning request and passes a permitted null result into a DOM mutation. A separate
digest-bound v2 harness patch replaces that operation with a deep `importNode`, guards a missing
next sibling, and retains the previously approved whole-second RFC3339 correction. The combined
patch is restricted to four upstream files and includes five regression tests. It is explicitly
`release_eligible=false` and does not alter TasteGeo server semantics.

The original v1 patch and all evidence bound to attempts 12 through 15 remain immutable. The v2
patch policy, patch digest and source revision are verified statically. No patched artifact was
built in this remediation; that build belongs to the separately approved attempt 16 boundary.

## Verification

- `cargo fmt --all -- --check`: pass.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: pass.
- `cargo test --workspace --all-features`: pass, including workspace doc tests.
- WFS focused parser, identifier serialization and BBOX regressions: pass.
- attempt-local PostGIS lock backend integration: pass.
- attempt-local CITE `GetFeatureWithLock` ALL/SOME integration: pass after loading the complete
  candidate environment binding. A prior diagnostic invocation that loaded only the database
  binding correctly rejected the unrelated data directory and was not an official suite run.
- `tools/test-wfs20-ets143-harness-patch-v2.ps1`: pass with five required tests; build false and
  attempt 16 false.
- `.runtime/wfs20-cite-attempt-16`, an attempt-16 container and an attempt-16 volume: absent.

## Consequences

The identified source and harness root causes are remediated and locally verified, but the 14
official failures are not reclassified as passes. A new explicit approval is required to build the
optimized native candidate and the policy-bound v2 ETS artifact, create a new zero-state fixture,
and execute WFS 2.0 attempt 16 exactly once. Failure must preserve that fixture and must not trigger
an automatic retry.

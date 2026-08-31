# ADR 0515: WFS 2.0 and WMTS CITE failure remediation

## Status

Accepted for local verification; official zero-state rerun remains pending explicit approval.

## Context

The preserved attempt-3 observations reported WFS 2.0 failures around non-specific BBOX,
`GetFeatureWithLock` resolve negotiation, transaction GML intrinsic values, replacement counts,
lock identifiers, and transaction exception semantics. WMTS failures showed an invalid
`TileMatrixSet` child order, a non-normative Web Mercator CRS identifier, exception locator and
media-type differences, and update-sequence handling differences.

## Decision

- A BBOX without a value reference binds to the first schema geometry/geography attribute. It
  still fails closed when no spatial attribute exists.
- Flat-feature `resolve=local` is accepted for `GetFeatureWithLock`; unsupported traversal depth
  and timeout semantics remain rejected.
- WFS-T accepts the schema-valid `codeSpace` metadata used by GML intrinsic scalar properties,
  emits `totalReplaced`, and maps invalid transaction values to `InvalidValue`.
- Generated lock identifiers are absolute `urn:uuid:` values in both memory and PostGIS lock
  backends.
- The local CITE forwarder selects reader credentials for read operations and admin credentials
  only for the fixed mutation/lock/managed-query operation allowlist. Neither credential is
  forwarded from the incoming request or written to evidence.
- WMTS capabilities use schema order, the normative Google Maps Compatible CRS identifier,
  locator-free version/update-sequence exceptions, and `application/xml` exception responses.

## Verification boundary

Unit tests and PowerShell self-tests must pass before a candidate is built. These changes do not
alter applicability or component evidence. Only a separately approved fresh zero-state WFS 2.0
and WMTS run may establish new official cardinality and zero-error evidence.

## Attempt 4 observation

The separately approved attempt 4 used one newly built optimized candidate and a fresh isolated
PostGIS volume. Both authenticated preflights passed. The WFS launcher failed before TEAM Engine
suite execution because an explicit shared environment file overrode the intended attempt-local
database binding; the runner-error evidence was preserved and no retry was made. WMTS executed once
and reported 62 total, 41 pass, 7 fail, 8 inherited failure and 6 skip. Therefore attempt 4 is
diagnostic only, the zero-error gate remains closed, and applicability/component evidence and
independent signing remain prohibited.

## Attempt 5 admission remediation

- Authenticated candidate execution now requires an explicit `CandidateAttemptDirectory`. The
  environment file, copied data directory, durable history, cache and state paths must all resolve
  below that one non-linked root. The environment-bound data directory must exactly equal the
  candidate data directory and the loopback PostGIS port must exactly match the attempt's bounded
  fresh-project/fresh-volume runtime metadata. A shared `.env`, a process-level override, a
  mismatched data directory or a shared/non-local database therefore fails before either the
  candidate or TEAM Engine starts.
- WMTS `UpdateSequence` compares numeric sequences numerically and opaque sequences using the
  server-defined lexical order, so an opaque value ordered before the current sequence returns the
  full capabilities document.
- Empty `Sections` is a missing-parameter error; malformed or unknown non-empty sections remain an
  invalid-parameter error.
- Every advertised `LegendURL`, including the default style, carries its exact style identifier.
  WMTS tile and feature-info lowering forwards the selected style to WMS instead of replacing it
  with an empty `STYLES` value.

These changes are locally testable admission and protocol corrections only. No new optimized
candidate or official attempt 5 execution is authorized by this ADR update.

## Attempt 5 observation

The separately approved attempt 5 admitted one new 187-file bounded source snapshot and invoked
the locked offline optimized build exactly once. The candidate remained bound to its source-tree
and dependency-lock digests. A fresh `tastegeo-wfs20-attempt5` PostGIS volume, two copied data
directories, separate history/cache/state paths and the attempt-local lock schema passed both
authenticated preflights.

WFS 2.0 ran exactly once and reported 183 total, 104 pass, 44 fail, zero inherited failure and 35
skip. The nine observable root assertions cover denied stored-query drop and invalid-feature insert,
three non-specific BBOX failures, lock-all/lock-some failures and a lock-hits exception mismatch.
WMTS ran exactly once and reported 62 total, 42 pass, 6 direct fail, 8 inherited failure and 6 skip.
UpdateSequence no longer fails directly; the remaining direct failures are five GetTile image/
sample-dimension assertions and the LegendURL resource assertion.

Both publications are preserved with `release_eligible=false`. The source snapshot, candidate
binary and both zero-state history documents remained unchanged, and the bounded publication scan
found no materialized credential or connection value. Neither suite was retried. Applicability,
component evidence, signing, GitHub workflows and revision 4 remain unchanged and prohibited from
promotion by these failed observations.

## Attempt 6 observation and next-source correction

The separately approved attempt 6 admitted one new 187-file bounded source snapshot and invoked
the locked offline optimized build exactly once. The build, source snapshot and binary bindings
passed. A fresh `tastegeo-wfs20-attempt6` project and PostGIS volume were created without changing
the shared services or prior attempts.

The WFS 2.0 runner was invoked exactly once but the candidate failed before readiness and before
TEAM Engine started. Diagnosis showed that the fixture omitted the three operator-created durable
lock tables required by the fail-closed lock backend. The runner-error publication is preserved and
WFS was not retried. The attempt-local lock migration was then applied and verified at exactly three
tables for the independent WMTS profile.

WMTS ran exactly once and reported 62 total, 42 pass, 6 direct fail, 8 inherited failure and 6
skip. All six direct failures are the LegendURL resource check and five GetTile image, format,
sample-dimension and transparency checks. A bounded post-run diagnostic reproduced HTTP 400 with
`InvalidParameterValue` for `STYLES`: the imported CITE layers omit explicit `defaultStyle`, while
GeoServer supplies its implicit global `generic` vector style. The native importer left the default
unset, so the otherwise correct WMTS pseudo-default-to-empty-WMS lowering could not resolve a WMS
style. The next source now resolves an absent vector layer default to workspace `generic` and then
global `generic`, only when that style actually exists. Unit tests cover the precedence and the
catalog/WMTS suites pass.

Attempt 6 remains diagnostic and `release_eligible=false`. Its fixture, runner publications and
structured observation are preserved. No suite was retried, and applicability/component evidence,
signing, GitHub workflows and revision 4 remain unchanged.

## Attempt 7 observation and next-source WMTS correction

The separately approved attempt 7 moved the durable PostGIS lock migration into the zero-state
admission boundary. The first preflight creates exactly three lock tables and their indexes in one
transaction and verifies the cascading foreign-key contract; every later preflight is verify-only.
The history admission check now also requires `chains` to be an array. After correcting the fresh
fixture's empty history document, both WFS 2.0 and WMTS preflights passed without reapplying the
migration.

One new 187-file bounded source snapshot was built exactly once with the locked offline optimized
profile. WFS 2.0 then ran exactly once and reported 183 total, 118 pass, 30 fail, zero inherited
failure and 35 skip. The remaining failures are confined to 12 transactional, 9 locking, 5 managed
stored-query and 4 feature-version tests. WMTS ran exactly once and reported 62 total, 42 pass,
6 direct fail, 8 inherited failure and 6 skip. Neither failed suite was retried.

A bounded post-run WMTS diagnostic reproduced HTTP 400 `InvalidParameterValue` at locator `Style`.
The catalog correctly imported GeoServer's implicit `generic` vector style, but the WMTS public
pseudo-style named `default` had been replaced by that WMS catalog style. The next source separates
the public WMTS default from the actual WMS default while retaining the latter as an accepted alias.
Formatting, workspace/all-target/all-feature Clippy with warnings denied, workspace/all-feature
tests and doc tests pass after the correction. A focused live ignored catalog-import test against
the attempt-local data directory also passes. This correction is not present in the attempt 7
binary and therefore is not represented as official conformance evidence.

Attempt 7 remains diagnostic and `release_eligible=false`. Its fixture, candidate, manifests, EARL
reports, sanitized logs and structured observation remain preserved. Applicability/component
evidence, signing, GitHub workflows and revision 4 were not executed or changed. A new candidate
and any official rerun require a separate approval.

## Attempt 8 observation

The separately approved attempt 8 fixed the remaining locally reproducible WFS transaction
boundary defects and passed formatting, warnings-denied all-feature/all-target Clippy, workspace
tests and doc tests. One new 187-file bounded snapshot was built exactly once with the locked
offline optimized profile. The fresh attempt-local PostGIS volume, copied data directories,
durable history files and lock schema passed both authenticated preflights; the lock migration was
applied exactly once.

The single WFS runner invocation then failed its fail-closed path-containment admission before the
candidate and TEAM Engine suite started. The profile directory had been supplied as the attempt
root even though the candidate binary is a sibling beneath the common attempt directory. The
failure was preserved and not retried, so attempt 8 provides no official WFS cardinality.

WMTS ran exactly once and retained the attempt-7 cardinality: 62 total, 42 pass, 6 direct fail,
8 inherited failure and 6 skip. Every direct failure is an image-response consumer of either a
LegendURL or GetTile. A separate same-binary diagnostic confirmed that a representative legend
request returned a WMS exception representation and a representative tile returned HTTP 400
`NoApplicableCode`; this diagnostic did not rerun the suite.

Attempt 8 is diagnostic and `release_eligible=false`. The fixture, optimized candidate, invocation
markers, WMTS EARL report and structured observation remain preserved. Applicability/component
evidence, signing, GitHub workflows and revision 4 remain unchanged. A future WFS or WMTS official
run requires a fresh zero-state attempt and separate approval.

## Attempt 9 source remediation (execution not authorized)

- The six direct attempt-8 WMTS failures shared one rendering boundary. GeoServer's global
  `generic` SLD combines a coverage rule, geometry-dimension rules and an `ElseFilter`. The native
  style parser previously rejected the `isCoverage()` / `dimension(geometry())` functions and the
  `ElseFilter`; when the style reached vector rendering, its raster branch could also become an
  unsupported draw command.
- The style IR now admits only the two exact bounded GeoServer dispatch functions, records the
  geometry dimension, supports `ElseFilter`, and applies those predicates per feature. Arbitrary
  function execution remains rejected. Vector acquisition removes raster-only branches, while a
  mixed generic legend renders vector swatches without compositing a raster background. Raster-only
  legend behavior is unchanged.
- The console runner now binds the candidate binary itself, as well as environment, data, history,
  cache and state, beneath one common attempt root. Its self-test proves the valid layout and rejects
  both a profile subdirectory masquerading as the common root and a binary outside the root.
- Focused style/WMS tests and an ignored live integration test against the preserved attempt-8
  isolated data directory and PostGIS verify that the real `generic` Legend and WMTS GetTile are
  decodable PNG images. This is local regression evidence only.

## Attempt 9 official observation

The separately approved attempt 9 created a fresh 187-file bounded source snapshot and built the
locked, offline optimized candidate exactly once. Source, dependency-lock and binary digests were
bound before execution and remained unchanged afterward. A new attempt-local PostGIS volume, two
independent copied data directories, independent durable-history/cache/state/log/result roots and
an attempt-local lock schema isolated the observation from shared services and data.

The first WMTS preflight detected sample-dimension fixture drift before either candidate or TEAM
Engine started. That failure was preserved, the drifted input was replaced with the previously
validated attempt-8 dimension fixture, and the preflight then passed. This was an admission repair,
not a suite retry. WFS lock migration was applied exactly once and both authenticated forwarding
and lock/history/PostGIS binding preflights passed.

WFS 2.0 then ran exactly once: 183 total, 108 pass, 40 fail, zero inherited failure and 35 skip.
EARL reduces the failures to two functional groups: stored-query deletion and invalid-feature
insertion. The failed suite was not rerun. WMTS ran exactly once and passed with 62 total, 58 pass,
zero failure, zero inherited failure and 4 skip. The remaining WMTS skips are the optional request
case, UpdateSequence request case and two TileMatrixSetLimits boundary cases.

Attempt 9 remains diagnostic and `release_eligible=false` because WFS is not zero-error. The fresh
fixture, invocation markers, sanitized logs, official reports and structured observation are
preserved. Applicability/component evidence was not updated, and signing, GitHub workflows and
revision 4 were not executed. A future WFS official run requires a corrected source, a new
zero-state attempt and separate exactly-once approval.

## Post-attempt-9 WFS authorization-forwarding correction

The two direct attempt-9 EARL failures and the remaining transaction, locking, stored-query and
feature-version cascade shared one authorization cause rather than two independent WFS engine
defects. TEAM Engine retained its initial `REQUEST=GetCapabilities` query when issuing later XML
POST operations. The authenticated forwarder consulted that stale query before the authoritative
XML entity, selected the reader credential for `Transaction` and `DropStoredQuery`, and caused the
first invalid-feature and stored-query lifecycle checks to receive HTTP 403. Subsequent tests then
operated on state that had never been created or mutated.

The forwarder now treats a bounded, safely parsed XML body as authoritative and falls back to KVP
only when no XML operation is available. Its self-test covers both conflict directions: a stale
read query cannot downgrade a write body, and a stale write query cannot upgrade a read body. The
authenticated candidate preflight now sends the exact conflicting URL/body shape, requires the
invalid feature to return OWS `InvalidValue` with HTTP 400, and performs a complete managed-query
create/drop lifecycle requiring HTTP 200. The lifecycle returns the in-memory managed-query state
to zero and does not modify PostGIS or durable feature history.

The preserved attempt-9 candidate passed the strengthened preflight without changing its binary or
history. PowerShell parsing, forwarder and console-runner self-tests, formatting, warnings-denied
all-target/all-feature Clippy, workspace all-feature tests and doc tests pass. This is source and
preflight evidence only: no attempt-10 snapshot, optimized candidate or official suite was created
or executed. Attempt 9 remains failed evidence, and its reports, fixture and invocation markers
remain unchanged.

## Attempt 10 official WFS observation

The separately approved attempt 10 bound the same 187-file Rust source snapshot plus the three
execution-tool digests and built one locked, offline optimized candidate exactly once. A fresh
Compose project and PostGIS volume, copied data directory, empty durable history and independent
cache/state/log/result roots passed the strengthened authenticated preflight. Invalid-feature
insertion reached the WFS handler as HTTP 400 `InvalidValue`, managed stored-query create/drop
returned HTTP 200, and the lock migration was applied exactly once.

The official WFS 2.0 suite then ran exactly once and was not retried. It reported 183 total,
112 pass, 36 fail, zero inherited failure and 35 skip. This removes the two attempt-9 HTTP 403
failures and improves the aggregate by four passes, but it does not establish zero-error evidence.
The remaining groups are 11 HTTP-400 write/lock/stored-query cascades, 10 TEAM Engine temporal
lexical-value errors, two non-absolute lock response URIs, stored-query exception mismatches,
transaction response/count mismatches, updated-property mismatches and feature-version navigation
gaps.

Source, dependency lock, candidate binary, execution tools and durable history remained unchanged.
The fixture, invocation markers, sanitized logs, EARL report and structured observation are
preserved with `release_eligible=false`. Applicability/component evidence was not updated, and
GitHub workflows, signing and revision 4 were not executed. A future official run requires new
source remediation, a new zero-state attempt and separate exactly-once approval.

## Post-attempt-10 WFS remediation (attempt 11 not authorized)

The 36 attempt-10 failures were traced to four bounded contract defects plus dependent test
cascades. Official CITE mutation and managed-query resources carry a leading XML declaration, but
the semantic transaction tree rejected every declaration even after the authorization envelope
had accepted it. The parser now permits exactly one declaration before the root while continuing
to reject declarations after content, processing instructions, document types and entity
references. Exact declaration-bearing Transaction, LockFeature and CreateStoredQuery fixtures are
regression tested.

WFS KVP `LockFeature` previously reached the XML-only handler with an empty entity. It now lowers
through the existing bounded `GetFeatureWithLock` query contract and rejoins the same authenticated,
owner-bound, atomic lease path. XML and KVP lock encodings therefore share filter, namespace,
expiry, action and resource ceilings.

The CITE PostGIS relations expose a required string primary key that is represented publicly by
`gml:id`. Insert and Replace now materialize only that exact required `id` descriptor from the
validated feature identifier before schema validation. PostGIS date-time text is normalized to an
XSD dateTime lexical form at GML feature and property-value serialization boundaries. Managed
stored queries accept both the parameterized PropertyIsLike template and a bounded fixed literal,
while unsupported languages, missing identifiers, duplicate identifiers and unsafe executable
templates remain fail closed.

Focused WFS and server integration regressions pass. `cargo fmt --all -- --check`, workspace
all-target/all-feature Clippy with warnings denied, workspace all-feature tests and doc tests also
pass. This is source-level closure only: no attempt-11 snapshot, optimized candidate, fixture or
official suite was built or run. Attempt 10 remains preserved failed evidence and
`release_eligible=false`; applicability/component evidence, signing, GitHub workflows and revision
4 remain unchanged. A fresh attempt-11 build and official WFS 2.0 execution require separate
exactly-once approval.

## Attempt 11 official WFS observation

The separately approved attempt 11 created a new bounded 187-file source snapshot at base revision
`d2e352c` and invoked the locked offline optimized build exactly once. Source, dependency-lock and
binary identities were recorded before any candidate execution. A fresh Compose project and
PostGIS volume, copied WFS data directory, empty durable history, independent runtime directories
and lock schema `tastegeo_wfs_lock_a11` isolated this observation from all shared services.

The authenticated forwarding and lock/history/PostGIS preflight ran once and passed, including the
zero-state lock migration. The official WFS 2.0 suite subsequently ran exactly once and was not
retried. It reported 183 total, 133 pass, 25 fail, zero inherited failure and 25 skip. The result is
an improvement over attempt 10 but is not zero-error evidence.

The remaining failures group as follows:

- Temporal filter: 10 failures. Instant/period requests still produce HTTP 400 in part of the
  matrix, and the period path does not accept the official RFC3339 `Z` lexical form.
- Transactional WFS: 5 failures. Supported insert, replace and update do not yet yield all expected
  status, count and post-mutation property semantics.
- Locking WFS: 6 failures. LockFeature/GetFeatureWithLock paths still return HTTP 400 in several
  cases, and two lock responses expose a non-absolute URI.
- Feature versions: 4 failures. Failed or incomplete prerequisite mutations leave delete/update/
  replace counts and predecessor/successor result nodes inconsistent with the versioning tests.

The suite legitimately changed the attempt-local durable history while exercising mutations; that
history and the paired database remain preserved for diagnosis. The candidate binary still matches
the source/binary and official execution manifests. The EARL report, summary, sanitized log,
execution manifest and structured observation are retained with `release_eligible=false`.
Applicability/component evidence was not updated, and GitHub workflows, signing and revision 4 were
not executed. Any further official run requires corrected source, a new zero-state attempt and a
new exactly-once approval.

## Post-attempt-11 source remediation (attempt 12 not authorized)

The 25 attempt-11 failures were reduced to source-side protocol defects and one independently
reproducible test-harness defect. The FES parser now accepts the bounded GML 3.2 temporal forms
used by the official resources: `frame` on `TimeInstant` and `TimePeriod`, direct
`beginPosition`/`endPosition` period boundaries, RFC 3339 `Z` values and offset values. Existing
ordering, type, namespace, depth and size checks remain fail closed.

Transaction geometry parsing now maps GML 3.2 `MultiCurve/curveMember/LineString` and
`MultiSurface/surfaceMember/Polygon` into the existing validated internal multi-geometry model.
This closes the shared Insert and Replace parser boundary without adding an unbounded generic GML
decoder. Declared `description` and `name` inherited from `AbstractFeatureType` are serialized in
the GML namespace even when GeoServer metadata omits `boundedBy`; this restores the post-update
`gml:name` contract.

Capabilities now advertise GET as well as POST for the already implemented KVP `LockFeature` and
`GetFeatureWithLock` paths, while Transaction remains POST-only. Locked snapshot validation uses
the published schema rather than the backing relation schema, keeping catalog projection and
datastore execution separated.

Four attempt-11 period assertions fail before sending an HTTP request. The pinned TEAM Engine
source converts an instant to a canonical string such as a whole-second RFC 3339 `Z` value and
then parses it with a formatter that requires a fractional-second field. Changing valid server
timestamps to nonzero fractional values would alter data semantics, so this is recorded as a
harness defect rather than weakening or falsifying the service contract. A corrected official
suite revision or an independently approved, digest-bound harness patch is required before a
zero-error official claim can include those assertions. The upstream `master` source identified
as `1.44-SNAPSHOT` was checked on 2026-08-29 and still contains the same mandatory-millisecond
formatter, so merely replacing the released 1.43 artifact with the current snapshot does not
close this defect.

Regression coverage includes the exact GML 3.2 temporal and aggregate-geometry shapes, inherited
GML-property serialization, lock GET endpoint publication and published-schema locked reads.
Formatting, warnings-denied workspace/all-target/all-feature Clippy, workspace all-feature tests
and doc tests pass. No attempt-12 snapshot, optimized build, fixture or official suite was created
or executed. Attempt 11 remains preserved failed evidence; applicability/component evidence,
GitHub workflows, signing and revision 4 remain unchanged.

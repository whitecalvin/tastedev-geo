# ADR 0484: Release environment preflight is profile-scoped and secret-safe

## Context

The first two release gates depend on operator-owned reference GeoServer and PostGIS settings. The
independent OGC and component verifiers also depend on certificate identity and issuer claims. A
manual audit could establish that names were missing, but it did not provide one reproducible command
that distinguished absent, invalid, inaccessible, connected, and not-run states. Passing a database
URL directly to `psql` would additionally expose credentials through the child process argument list.

## Decision

Add `tools/test-release-environment-preflight.ps1` with `differential`, `ogc-verification`,
`component-verification`, and `all` profiles. It reads process, user, and machine environments plus at
most one bounded, regular environment file. It rejects ambiguous files, duplicate names, malformed
values, inaccessible data directories, embedded user information, queries, or fragments in the
reference URL, redirects, unbounded response reads, and unsupported PostGIS URL query parameters.

Missing and invalid inputs are emitted only as variable names. Optional connectivity uses a bounded
WMS capabilities request with the reader identity and a bounded `SELECT 1` PostGIS probe. The
PostGIS URL is decomposed into child-only libpq environment variables and never supplied as a
`psql` argument or written into the parent environment. The connection timeout is fixed at five
seconds, caller attempts to override it through URL query parameters are rejected, and the complete
child process is killed after 15 seconds. Probe failures are reported only as PASS, FAIL, or
TOOL_MISSING.

Add `tools/test-release-environment-preflight-policy.ps1` to exercise synthetic values and reject
source changes that could expose a setting or place the database URL in process arguments. Run this
policy test in the ordinary bounded pull-request fast job; do not run external connectivity in CI.
Make the live preflight the first executable step in the differential release-evidence runbook.

## Consequences

Operators now have a deterministic, no-value-output precondition for the first release gates and for
independent signature verification. A preflight PASS proves only input shape, path access, and, when
requested, basic connectivity. It does not prove same-identity differential parity, cancellation,
timeout recovery, trust-root approval, component authenticity, or release readiness. The current
live result remains HOLD because required names are absent, so no external request was attempted and
no PASS evidence was invented.

# ADR 0449: Preserve every official OGC CITE suite report

- Status: accepted
- Date: 2026-08-23

## Context

The core profile names seven distinct official executable test suites: WMS 1.1.1 and 1.3.0; WFS
1.0.0, 1.1.0, and 2.0.0; WMTS 1.0.0; and WCS 1.0.0. The prior evidence schema allowed only one
report for each service-level CITE case. Its combined WMS and WFS version strings could therefore
not retain all raw suite results, and an operator could not produce complete evidence without
discarding five-version cardinality.

## Decision

Keep the four service-level conformance case IDs, but require seven uniquely identified report
records. Each report has an exact service case, single protocol version, allowlisted official suite
ID, suite version, exact suite source commit, raw result format/path/digest, and byte count. Bind a
pinned TEAM Engine source commit at the manifest and signed execution-statement level.

Keep the authoritative TEAM Engine and seven ETS pins in
`docs/ogc-cite-suite-policy.json`. Both the manifest and execution statement carry the SHA-256 of
those exact policy bytes. Intake recomputes that digest and requires every TEAM Engine version/commit
and suite version/commit to equal the checked-in policy. The HOLD handoff verifier repeats the same
check so consistently relabelling both placeholder documents cannot bypass the policy.

Upgrade the external manifest to schema 3 and runner statement to schema 2. Require exact report IDs
for `ets-wms11`, `ets-wms13`, `ets-wfs10`, `ets-wfs11`, `ets-wfs20`, `ets-wmts10`, and `ets-wcs10`.
The four service artifacts materialize their complete sorted report arrays rather than one lossy
record. Preserve the seven-report/four-case distinction in both intake markers and `SUPPLY-046`.

## Consequences

No service version can be silently omitted, collapsed into another suite result, or relabelled under
a different official ETS. A valid-looking but unpinned TEAM Engine or ETS commit, or a manifest whose
policy digest differs from the checked-in bytes, also fails closed. Existing schema-2 manifests and
schema-1 runner statements fail closed and must be regenerated from a real run. Templates remain
HOLD-safe placeholders. This contract does not download, execute, accredit, or sign a suite; seven
actual passing raw reports and verified external runner provenance are still required.
